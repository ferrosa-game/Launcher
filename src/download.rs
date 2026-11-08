use crate::api::{ApiError, base_url, client};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc::UnboundedSender;

#[cfg(target_os = "windows")]
const PLATFORM: &str = "windows-x64";
#[cfg(target_os = "macos")]
const PLATFORM: &str = "macos-arm64";
#[cfg(all(unix, not(target_os = "macos")))]
const PLATFORM: &str = "linux-x64";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Manifest {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub enum Progress {
    Downloading { received: u64, total: u64 },
    Verifying,
    Extracting,
    Done,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Installed {
    pub version: Option<String>,
    pub path: Option<PathBuf>,
}

fn client_root() -> Result<PathBuf, ApiError> {
    let root = dirs::data_dir()
        .ok_or_else(|| ApiError::io("no application data directory".to_string()))?
        .join("com.playferrosa.launcher")
        .join("client");

    fs::create_dir_all(&root).map_err(|error| ApiError::io(error.to_string()))?;

    Ok(root)
}

fn state_file() -> Result<PathBuf, ApiError> {
    Ok(client_root()?.join("installed.json"))
}

pub fn client_installed() -> Installed {
    let Ok(path) = state_file() else {
        return Installed::default();
    };

    let Ok(raw) = fs::read_to_string(&path) else {
        return Installed::default();
    };

    let installed: Installed = serde_json::from_str(&raw).unwrap_or_default();

    match &installed.path {
        Some(dir) if dir.exists() => installed,
        _ => Installed::default(),
    }
}

pub async fn client_manifest() -> Result<Manifest, ApiError> {
    let response = client()
        .get(format!("{}/version?platform={PLATFORM}", base_url()))
        .send()
        .await
        .map_err(ApiError::offline)?;

    if !response.status().is_success() {
        return Err(ApiError::http(response.status().as_u16()));
    }

    response.json().await.map_err(ApiError::decode)
}

pub async fn install_client(on_progress: UnboundedSender<Progress>) -> Result<Installed, ApiError> {
    let manifest = client_manifest().await?;
    let root = client_root()?;
    let archive = root.join(format!("{}.part", manifest.version));

    download(&manifest, &archive, &on_progress).await?;

    let _ = on_progress.send(Progress::Extracting);

    let target = root.join(&manifest.version);
    let staging = root.join(format!(".staging-{}", manifest.version));
    let unpack_from = archive.clone();
    let unpack_to = staging.clone();

    tokio::task::spawn_blocking(move || unpack(&unpack_from, &unpack_to))
        .await
        .map_err(|error| ApiError::io(error.to_string()))??;

    let _ = fs::remove_file(&archive);

    if target.exists() {
        fs::remove_dir_all(&target).map_err(|error| ApiError::io(error.to_string()))?;
    }

    fs::rename(&staging, &target).map_err(|error| ApiError::io(error.to_string()))?;

    let installed = Installed { version: Some(manifest.version.clone()), path: Some(target) };

    let encoded = serde_json::to_string(&installed).map_err(|error| ApiError::io(error.to_string()))?;

    fs::write(state_file()?, encoded).map_err(|error| ApiError::io(error.to_string()))?;

    let _ = on_progress.send(Progress::Done);

    Ok(installed)
}

async fn download(
    manifest: &Manifest,
    destination: &Path,
    on_progress: &UnboundedSender<Progress>,
) -> Result<(), ApiError> {
    let response = client()
        .get(&manifest.url)
        .send()
        .await
        .map_err(ApiError::offline)?;

    if !response.status().is_success() {
        return Err(ApiError::http(response.status().as_u16()));
    }

    let total = response.content_length().unwrap_or(manifest.size);
    let mut file = tokio::fs::File::create(destination)
        .await
        .map_err(|error| ApiError::io(error.to_string()))?;

    let mut hasher = Sha256::new();
    let mut received: u64 = 0;
    let mut announced: u64 = 0;
    let mut stream = response.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(ApiError::offline)?;

        hasher.update(&chunk);
        file.write_all(&chunk)
            .await
            .map_err(|error| ApiError::io(error.to_string()))?;

        received += chunk.len() as u64;

        if received - announced >= 512 * 1024 {
            announced = received;
            let _ = on_progress.send(Progress::Downloading { received, total });
        }
    }

    file.flush()
        .await
        .map_err(|error| ApiError::io(error.to_string()))?;

    let _ = on_progress.send(Progress::Downloading { received, total: received });
    let _ = on_progress.send(Progress::Verifying);

    let digest = hex(&hasher.finalize());

    if !digest.eq_ignore_ascii_case(&manifest.sha256) {
        let _ = fs::remove_file(destination);

        return Err(ApiError::integrity(format!("expected {}, got {digest}", manifest.sha256)));
    }

    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unpack(archive: &Path, destination: &Path) -> Result<(), ApiError> {
    if destination.exists() {
        fs::remove_dir_all(destination).map_err(|error| ApiError::io(error.to_string()))?;
    }

    fs::create_dir_all(destination).map_err(|error| ApiError::io(error.to_string()))?;

    let file = fs::File::open(archive).map_err(|error| ApiError::io(error.to_string()))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|error| ApiError::archive(error.to_string()))?;

    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|error| ApiError::archive(error.to_string()))?;

        let Some(relative) = entry.enclosed_name() else {
            return Err(ApiError::archive("archive entry escapes the install directory".to_string()));
        };

        let path = destination.join(relative);

        if entry.is_dir() {
            fs::create_dir_all(&path).map_err(|error| ApiError::io(error.to_string()))?;

            continue;
        }

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| ApiError::io(error.to_string()))?;
        }

        let mut out = fs::File::create(&path).map_err(|error| ApiError::io(error.to_string()))?;
        io::copy(&mut entry, &mut out).map_err(|error| ApiError::io(error.to_string()))?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            if let Some(mode) = entry.unix_mode() {
                let _ = fs::set_permissions(&path, fs::Permissions::from_mode(mode));
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn archive_with(name: &str, entries: &[(&str, &[u8])]) -> PathBuf {
        let dir = std::env::temp_dir().join("ferrosa-zip-tests");
        let _ = fs::create_dir_all(&dir);

        let path = dir.join(format!("{name}.zip"));
        let file = fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);

        for (entry, body) in entries {
            zip.start_file(*entry, SimpleFileOptions::default()).unwrap();
            zip.write_all(body).unwrap();
        }

        zip.finish().unwrap();

        path
    }

    #[test]
    fn extracts_normal_entries() {
        let archive = archive_with("normal", &[("ferrosa.exe", b"binary"), ("data/map.sbc", b"map")]);
        let out = archive.parent().unwrap().join("out-normal");

        unpack(&archive, &out).unwrap();

        assert_eq!(fs::read(out.join("ferrosa.exe")).unwrap(), b"binary");
        assert_eq!(fs::read(out.join("data/map.sbc")).unwrap(), b"map");
    }

    #[test]
    fn rejects_path_traversal() {
        let archive = archive_with("traversal", &[("../escaped.txt", b"nope")]);
        let out = archive.parent().unwrap().join("out-traversal");

        assert!(unpack(&archive, &out).is_err());
    }
}
