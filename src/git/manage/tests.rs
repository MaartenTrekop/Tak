use super::*;

#[test]
fn deelt_conflicten_op() {
    let text = "a\n<<<<<<< HEAD\nmijn\r\n=======\nhun\n>>>>>>> main\nb\n<<<<<<< HEAD\nx\n||||||| basis\no\n=======\ny\n>>>>>>> main\n";
    let s = parse_conflicts(text);
    assert_eq!(s.len(), 4);
    assert_eq!(s[0], ConflictSegment::Text("a\n".into()));
    assert_eq!(
        s[1],
        ConflictSegment::Conflict {
            ours: "mijn\r\n".into(),
            base: None,
            theirs: "hun\n".into(),
            ours_label: "HEAD".into(),
            theirs_label: "main".into()
        }
    );
    assert_eq!(s[2], ConflictSegment::Text("b\n".into()));
    match &s[3] {
        ConflictSegment::Conflict { base, .. } => assert_eq!(base.as_deref(), Some("o\n")),
        _ => panic!(),
    }
    // Zonder markeringen: één stuk tekst. "=======" alleen is geen conflict.
    assert_eq!(
        parse_conflicts("x\n=======\ny\n"),
        vec![ConflictSegment::Text("x\n=======\ny\n".into())]
    );
}

#[test]
fn namen_van_remotes() {
    for ok in ["origin", "upstream", "fork-2", "a.b_c"] {
        assert!(check_remote_name(ok).is_ok(), "{ok}");
    }
    for bad in ["", "-x", ".x", "a b", "a/b", "é"] {
        assert!(check_remote_name(bad).is_err(), "{bad}");
    }
}
