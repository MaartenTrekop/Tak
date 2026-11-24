use super::scan_repos;

#[test]
fn find_repositories_in_a_directory() {
    let root = std::env::temp_dir().join(format!("tak-scan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for dir in [
        "beta/.git",
        "Alfa/.git",
        "group/gamma/.git",
        "group/gamma/inside/.git",
        ".hidden/delta/.git",
        "node_modules/epsilon/.git",
        "deep/a/b/.git",
        "empty",
    ] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    let found = scan_repos(root.display().to_string()).unwrap();
    let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Alfa", "beta", "gamma"]);
    assert!(scan_repos(root.join("does-not-exist").display().to_string()).is_err());
    let _ = std::fs::remove_dir_all(&root);
}
