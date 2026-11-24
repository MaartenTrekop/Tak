/// The Windows recycle bin works; the directory is gone afterwards.
#[test]
#[cfg(windows)]
fn directory_to_trash() {
    let dir = std::env::temp_dir().join(format!("tak-trash-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("sub/a.txt"), "a").unwrap();
    trash::delete(&dir).unwrap();
    assert!(!dir.exists());
}
