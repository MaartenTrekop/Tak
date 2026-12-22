use super::*;

/// The first six fields and the subject; no symref and no worktree.
fn line(fields: [&str; 7]) -> String {
    full(fields, "", "")
}

fn full(fields: [&str; 7], symref: &str, worktree: &str) -> String {
    let mut f = fields.to_vec();
    f.insert(6, worktree);
    f.insert(6, symref);
    f.join("\x1f") + "\n"
}

#[test]
fn knows_the_default_branch_and_other_worktrees() {
    let row = |name: &'static str, head: &'static str| [name, "aaa", "", "", head, "1", "s"];
    let out = full(row("refs/heads/a", "*"), "", "/work/here")
        + &full(row("refs/heads/b", " "), "", "/work/there")
        + &full(
            row("refs/remotes/origin/HEAD", " "),
            "refs/remotes/origin/develop",
            "",
        )
        + &line(row("refs/remotes/origin/develop", " "))
        + &line(row("refs/remotes/origin/main", " "))
        + &line(row("refs/remotes/other/main", " "));
    let b = parse(&out).unwrap();
    assert_eq!(b[0].worktree, None, "this is the worktree Tak has open");
    assert_eq!(b[1].worktree.as_deref(), Some("/work/there"));
    let defaults: Vec<&str> = b
        .iter()
        .filter(|b| b.is_default)
        .map(|b| b.name.as_str())
        .collect();
    assert_eq!(defaults, ["origin/develop", "other/main"]);
}

#[test]
fn reads_local_and_remote() {
    let out = line([
        "refs/heads/main",
        "aaa",
        "origin/main",
        "",
        "*",
        "1700000000",
        "first commit",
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
        "first commit",
    ]) + &line([
        "refs/remotes/origin/main",
        "aaa",
        "",
        "",
        " ",
        "1700000000",
        "first commit",
    ]);
    let b = parse(&out).unwrap();
    assert_eq!(b.len(), 3, "origin/HEAD does not count");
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
fn reads_only_ahead_only_behind_and_gone() {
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
    assert!(tracking("o/x", "something odd").is_err());
}

#[test]
fn subject_may_contain_separator() {
    let out = line([
        "refs/heads/a",
        "aaa",
        "",
        "",
        " ",
        "1",
        "title\x1fwith separator",
    ]);
    assert_eq!(
        parse(&out).unwrap()[0].last_commit_subject,
        "title\x1fwith separator"
    );
}
