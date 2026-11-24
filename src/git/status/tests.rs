use super::*;

#[test]
fn reads_branch_and_ahead_behind() {
    let out = "# branch.oid abc\0# branch.head feature/x\0# branch.upstream origin/feature/x\0# branch.ab +2 -3\0";
    let s = parse(out).unwrap();
    assert_eq!(s.branch.as_deref(), Some("feature/x"));
    assert_eq!(s.upstream.as_deref(), Some("origin/feature/x"));
    assert_eq!((s.ahead, s.behind), (2, 3));
    assert!(s.is_clean());
}

#[test]
fn detached_head_has_no_branch() {
    let s = parse("# branch.oid abc\0# branch.head (detached)\0").unwrap();
    assert_eq!(s.branch, None);
}

#[test]
fn reads_staged_and_unstaged() {
    let out = "1 M. N... 100644 100644 100644 aaa bbb src/a.rs\0\
               1 .M N... 100644 100644 100644 aaa aaa path with space.txt\0\
               1 A. N... 000000 100644 100644 000 bbb new.rs\0\
               ? loose file.txt\0";
    let s = parse(out).unwrap();
    assert_eq!(s.changes.len(), 4);
    assert_eq!(s.changes[0].staged, Some(ChangeKind::Modified));
    assert_eq!(s.changes[0].unstaged, None);
    assert_eq!(s.changes[1].path, "path with space.txt");
    assert_eq!(s.changes[1].unstaged, Some(ChangeKind::Modified));
    assert_eq!(s.changes[2].staged, Some(ChangeKind::Added));
    assert_eq!(s.changes[3].path, "loose file.txt");
    assert_eq!(s.changes[3].unstaged, Some(ChangeKind::Untracked));
}

#[test]
fn reads_rename_with_old_path() {
    let out = "2 R. N... 100644 100644 100644 aaa aaa R100 new name.rs\0old name.rs\0? x\0";
    let s = parse(out).unwrap();
    assert_eq!(s.changes[0].path, "new name.rs");
    assert_eq!(s.changes[0].original_path.as_deref(), Some("old name.rs"));
    assert_eq!(s.changes[0].staged, Some(ChangeKind::Renamed));
    assert_eq!(s.changes[1].path, "x");
}

#[test]
fn reads_conflict() {
    let out = "u UU N... 100644 100644 100644 100644 a b c src/status.rs\0";
    let s = parse(out).unwrap();
    assert!(s.changes[0].conflicted);
    assert_eq!(s.changes[0].path, "src/status.rs");
}

#[test]
fn broken_rule_gives_error() {
    assert!(parse("1 M.\0").is_err());
    assert!(parse("x something\0").is_err());
}
