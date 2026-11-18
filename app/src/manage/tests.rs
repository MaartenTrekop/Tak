/// De prullenbak van Windows werkt; de map staat er daarna niet meer.
#[test]
#[cfg(windows)]
fn map_naar_de_prullenbak() {
    let dir = std::env::temp_dir().join(format!("tak-trash-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("sub/a.txt"), "a").unwrap();
    trash::delete(&dir).unwrap();
    assert!(!dir.exists());
}
