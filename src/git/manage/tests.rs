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

fn l(text: &str) -> Vec<String> {
    text.split_inclusive('\n').map(str::to_string).collect()
}

#[test]
fn three_way_takes_one_sided_changes_and_finds_conflicts() {
    let base = l("use x;\nenum S {\n  A,\n  B,\n}\nfn f() {\n  old()\n}\n");
    let ours = l("use x;\nenum S {\n  A,\n  B,\n  Mine,\n}\nfn f() {\n  ours()\n}\n");
    let theirs = l("// doc\nuse x;\nenum S {\n  A,\n  B,\n  Theirs,\n}\nfn f() {\n  theirs()\n}\n");
    let parts = three_way(&base, &ours, &theirs);
    assert_eq!(
        parts,
        vec![
            ThreeWayPart::Auto {
                from: Origin::Theirs,
                base: vec![],
                lines: l("// doc\n")
            },
            ThreeWayPart::Same(l("use x;\nenum S {\n  A,\n  B,\n")),
            ThreeWayPart::Conflict {
                base: vec![],
                ours: l("  Mine,\n"),
                theirs: l("  Theirs,\n")
            },
            ThreeWayPart::Same(l("}\nfn f() {\n")),
            ThreeWayPart::Conflict {
                base: l("  old()\n"),
                ours: l("  ours()\n"),
                theirs: l("  theirs()\n")
            },
            ThreeWayPart::Same(l("}\n")),
        ]
    );
}

#[test]
fn three_way_same_change_on_both_sides_is_not_a_conflict() {
    let base = l("a\nb\nc\n");
    let same = l("a\nB\nc\n");
    let ours_only = l("a\nb\nc\nd\n");
    assert_eq!(
        three_way(&base, &same, &same),
        vec![
            ThreeWayPart::Same(l("a\n")),
            ThreeWayPart::Auto {
                from: Origin::Both,
                base: l("b\n"),
                lines: l("B\n")
            },
            ThreeWayPart::Same(l("c\n")),
        ]
    );
    assert_eq!(
        three_way(&base, &ours_only, &base),
        vec![
            ThreeWayPart::Same(l("a\nb\nc\n")),
            ThreeWayPart::Auto {
                from: Origin::Ours,
                base: vec![],
                lines: l("d\n")
            },
        ]
    );
    // Without a base (added on both sides): one conflict with everything.
    assert_eq!(
        three_way(&[], &l("x\n"), &l("y\n")),
        vec![ThreeWayPart::Conflict {
            base: vec![],
            ours: l("x\n"),
            theirs: l("y\n")
        }]
    );
}
