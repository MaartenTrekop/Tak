use super::*;

fn line(fields: [&str; 7]) -> String {
    fields.join("\x1f") + "\n"
}

#[test]
fn leest_lokaal_en_remote() {
    let out = line([
        "refs/heads/main",
        "aaa",
        "origin/main",
        "",
        "*",
        "1700000000",
        "eerste commit",
    ]) + &line([
        "refs/heads/feature/x",
        "bbb",
        "origin/feature/x",
        "ahead 2, behind 3",
        " ",
        "1700000100",
        "werk",
    ]) + &line([
        "refs/remotes/origin/HEAD",
        "aaa",
        "",
        "",
        " ",
        "1700000000",
        "eerste commit",
    ]) + &line([
        "refs/remotes/origin/main",
        "aaa",
        "",
        "",
        " ",
        "1700000000",
        "eerste commit",
    ]);
    let b = parse(&out).unwrap();
    assert_eq!(b.len(), 3, "origin/HEAD telt niet mee");
    assert_eq!(b[0].name, "main");
    assert!(b[0].is_head);
    assert_eq!(
        b[0].tracking,
        Tracking::Counts {
            ahead: 0,
            behind: 0
        }
    );
    assert_eq!(
        b[1].tracking,
        Tracking::Counts {
            ahead: 2,
            behind: 3
        }
    );
    assert_eq!(b[2].kind, BranchKind::Remote);
    assert_eq!(b[2].name, "origin/main");
    assert_eq!(b[2].tracking, Tracking::None);
}

#[test]
fn leest_alleen_vooruit_alleen_achter_en_verdwenen() {
    assert_eq!(
        tracking("o/x", "ahead 4").unwrap(),
        Tracking::Counts {
            ahead: 4,
            behind: 0
        }
    );
    assert_eq!(
        tracking("o/x", "behind 1").unwrap(),
        Tracking::Counts {
            ahead: 0,
            behind: 1
        }
    );
    assert_eq!(tracking("o/x", "gone").unwrap(), Tracking::Gone);
    assert_eq!(tracking("", "").unwrap(), Tracking::None);
    assert!(tracking("o/x", "iets raars").is_err());
}

#[test]
fn onderwerp_mag_scheidingsteken_bevatten() {
    let out = line([
        "refs/heads/a",
        "aaa",
        "",
        "",
        " ",
        "1",
        "titel\x1fmet teken",
    ]);
    assert_eq!(
        parse(&out).unwrap()[0].last_commit_subject,
        "titel\x1fmet teken"
    );
}
