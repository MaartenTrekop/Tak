use super::*;

#[test]
fn splits_conflicts() {
    let text = "a\n<<<<<<< HEAD\nmine\r\n=======\ntheirs\n>>>>>>> main\nb\n<<<<<<< HEAD\nx\n||||||| base\no\n=======\ny\n>>>>>>> main\n";
    let s = parse_conflicts(text);
    assert_eq!(s.len(), 4);
    assert_eq!(s[0], ConflictSegment::Text("a\n".into()));
    assert_eq!(
        s[1],
        ConflictSegment::Conflict {
            ours: "mine\r\n".into(),
            base: None,
            theirs: "theirs\n".into(),
            ours_label: "HEAD".into(),
            theirs_label: "main".into()
        }
    );
    assert_eq!(s[2], ConflictSegment::Text("b\n".into()));
    match &s[3] {
        ConflictSegment::Conflict { base, .. } => assert_eq!(base.as_deref(), Some("o\n")),
        _ => panic!(),
    }
    // Without markers: one piece of text. "=======" alone is not a conflict.
    assert_eq!(
        parse_conflicts("x\n=======\ny\n"),
        vec![ConflictSegment::Text("x\n=======\ny\n".into())]
    );
}

#[test]
fn remote_names() {
    for ok in ["origin", "upstream", "fork-2", "a.b_c"] {
        assert!(check_remote_name(ok).is_ok(), "{ok}");
    }
    for bad in ["", "-x", ".x", "a b", "a/b", "é"] {
        assert!(check_remote_name(bad).is_err(), "{bad}");
    }
}
