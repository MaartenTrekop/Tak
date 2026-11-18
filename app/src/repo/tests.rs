use super::scan_repos;

#[test]
fn repositories_in_een_map_vinden() {
    let root = std::env::temp_dir().join(format!("tak-scan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for dir in [
        "beta/.git",
        "Alfa/.git",
        "groep/gamma/.git",
        "groep/gamma/binnen/.git",
        ".verborgen/delta/.git",
        "node_modules/epsilon/.git",
        "diep/a/b/.git",
        "leeg",
    ] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    let found = scan_repos(root.display().to_string()).unwrap();
    let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Alfa", "beta", "gamma"]);
    assert!(scan_repos(root.join("bestaat-niet").display().to_string()).is_err());
    let _ = std::fs::remove_dir_all(&root);
}
