use keyring::Entry;

#[test]
fn credential_round_trips() {
    let entry = Entry::new("com.playferrosa.launcher.test", "roundtrip").expect("open entry");

    entry.set_password("hunter2").expect("write");
    assert_eq!(entry.get_password().expect("read"), "hunter2");

    entry.delete_credential().expect("delete");
    assert!(entry.get_password().is_err(), "credential should be gone");
}
