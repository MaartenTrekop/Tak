use super::*;

#[test]
fn leest_branch_en_vooruit_achter() {
    let out = "# branch.oid abc\0# branch.head feature/x\0# branch.upstream origin/feature/x\0# branch.ab +2 -3\0";
    let s = parse(out).unwrap();
    assert_eq!(s.branch.as_deref(), Some("feature/x"));
    assert_eq!(s.upstream.as_deref(), Some("origin/feature/x"));
    assert_eq!((s.ahead, s.behind), (2, 3));
    assert!(s.is_clean());
}

#[test]
fn losse_head_heeft_geen_branch() {
    let s = parse("# branch.oid abc\0# branch.head (detached)\0").unwrap();
    assert_eq!(s.branch, None);
}

#[test]
fn leest_gestaged_en_niet_gestaged() {
    let out = "1 M. N... 100644 100644 100644 aaa bbb src/a.rs\0\
               1 .M N... 100644 100644 100644 aaa aaa pad met spatie.txt\0\
               1 A. N... 000000 100644 100644 000 bbb nieuw.rs\0\
               ? los bestand.txt\0";
    let s = parse(out).unwrap();
    assert_eq!(s.changes.len(), 4);
    assert_eq!(s.changes[0].staged, Some(ChangeKind::Modified));
    assert_eq!(s.changes[0].unstaged, None);
    assert_eq!(s.changes[1].path, "pad met spatie.txt");
    assert_eq!(s.changes[1].unstaged, Some(ChangeKind::Modified));
    assert_eq!(s.changes[2].staged, Some(ChangeKind::Added));
    assert_eq!(s.changes[3].path, "los bestand.txt");
    assert_eq!(s.changes[3].unstaged, Some(ChangeKind::Untracked));
}

#[test]
fn leest_hernoeming_met_oud_pad() {
    let out = "2 R. N... 100644 100644 100644 aaa aaa R100 nieuw naam.rs\0oud naam.rs\0? x\0";
    let s = parse(out).unwrap();
    assert_eq!(s.changes[0].path, "nieuw naam.rs");
    assert_eq!(s.changes[0].original_path.as_deref(), Some("oud naam.rs"));
    assert_eq!(s.changes[0].staged, Some(ChangeKind::Renamed));
    assert_eq!(s.changes[1].path, "x");
}

#[test]
fn leest_conflict() {
    let out = "u UU N... 100644 100644 100644 100644 a b c src/status.rs\0";
    let s = parse(out).unwrap();
    assert!(s.changes[0].conflicted);
    assert_eq!(s.changes[0].path, "src/status.rs");
}

#[test]
fn kapotte_regel_geeft_fout() {
    assert!(parse("1 M.\0").is_err());
    assert!(parse("x iets\0").is_err());
}
