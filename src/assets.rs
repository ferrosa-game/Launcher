use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;

pub const LOGO: &str = "ferrosa-logo-dark.png";

pub const DOS: &str = "Fixedsys (Ferrosa)";
pub const VCR: &str = "VCR OSD Mono (Ferrosa)";
pub const SLAB: &str = "RockwellStd (Ferrosa)";

pub const FAMILIES: [&str; 3] = [DOS, VCR, SLAB];

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == LOGO {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/ferrosa-logo-dark.png"
            ))));
        }

        Ok(None)
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(vec![SharedString::from(LOGO)])
    }
}

pub fn fonts() -> Vec<Cow<'static, [u8]>> {
    vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/fixedsys.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/vcr.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/rockwell.ttf")),
    ]
}
