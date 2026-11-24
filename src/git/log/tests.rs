use super::*;

#[test]
fn reads_commits_with_labels() {
    let out = "aaaaaaaaaa\x1fbbbb cccc\x1fSanne\x1f1700000200\x1fHEAD -> main, tag: v2.4, origin/main, origin/HEAD\x1fmerge: export\x1e\n\
               bbbb\x1f\x1fDaan\x1f1700000100\x1f\x1ffirst commit\x1e\n";
    let c = parse(out).unwrap();
    assert_eq!(c.len(), 2);
    assert_eq!(c[0].short_id(), "aaaaaaa");
    assert_eq!(c[0].parents, vec!["bbbb", "cccc"]);
    assert!(c[0].is_head);
    assert_eq!(c[0].branches, vec!["main", "origin/main"]);
    assert_eq!(c[0].tags, vec!["v2.4"]);
    assert_eq!(c[1].parents.len(), 0);
    assert!(!c[1].is_head);
    assert_eq!(c[1].subject, "first commit");
}

#[test]
fn detached_head_without_branch() {
    let c = parse("aaaa\x1f\x1fYou\x1f1\x1fHEAD\x1ftest\x1e\n").unwrap();
    assert!(c[0].is_head);
    assert!(c[0].branches.is_empty());
}

#[test]
fn shallow_clone_boundary_is_not_a_branch() {
    let c =
        parse("aaaa\x1f\x1fYou\x1f1\x1fHEAD -> main, grafted, origin/main\x1ftest\x1e\n").unwrap();
    assert_eq!(c[0].branches, vec!["main", "origin/main"]);
}

#[test]
fn empty_output_is_empty_history() {
    assert!(parse("").unwrap().is_empty());
}

#[test]
fn broken_rule_gives_error() {
    assert!(parse("aaaa\x1fbbbb\x1e").is_err());
    assert!(parse("a\x1f\x1fx\x1fnot-a-number\x1f\x1fs\x1e").is_err());
}
