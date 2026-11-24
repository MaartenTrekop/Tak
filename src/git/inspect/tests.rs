use super::*;

#[test]
fn renames_from_numstat() {
    assert_eq!(split_rename("src/a.rs"), (None, "src/a.rs".into()));
    assert_eq!(
        split_rename("old.rs => new.rs"),
        (Some("old.rs".into()), "new.rs".into())
    );
    assert_eq!(
        split_rename("src/{old => new}/x.rs"),
        (Some("src/old/x.rs".into()), "src/new/x.rs".into())
    );
    assert_eq!(
        split_rename("src/{ => sub}/x.rs"),
        (Some("src/x.rs".into()), "src/sub/x.rs".into())
    );
    assert_eq!(
        parse_numstat("3\t1\ta.rs"),
        Some((Some(3), Some(1), "a.rs".into(), None))
    );
    assert_eq!(
        parse_numstat("-\t-\tlogo.png"),
        Some((None, None, "logo.png".into(), None))
    );
}

#[test]
fn only_hashes_and_paths_inside_worktree() {
    assert!(check_rev("a41c9e2").is_ok());
    for bad in ["", "abc", "--all", "HEAD", "a41c9e2 x", "g41c9e2"] {
        assert!(check_rev(bad).is_err(), "{bad}");
    }
    assert!(check_path("src/a.rs").is_ok());
    for bad in ["", "../a", "/etc/passwd", "a/../../b"] {
        assert!(check_path(bad).is_err(), "{bad}");
    }
    assert!(check_query("  ").is_err());
    assert!(check_query("a\nb").is_err());
    assert_eq!(check_query(" status ").unwrap(), "status");
    assert_eq!(glob_escape("a*[b]?"), "a\\*\\[b\\]\\?");
}
