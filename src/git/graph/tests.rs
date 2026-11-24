use super::*;

fn commit(id: &str, parents: &[&str]) -> Commit {
    Commit {
        id: id.into(),
        parents: parents.iter().map(|p| p.to_string()).collect(),
        author: String::new(),
        time: 0,
        branches: Vec::new(),
        tags: Vec::new(),
        is_head: false,
        subject: String::new(),
    }
}

#[test]
fn straight_line_stays_in_one_column() {
    let rows = layout(&[commit("c", &["b"]), commit("b", &["a"]), commit("a", &[])]);
    assert!(rows.iter().all(|r| r.lane == 0 && r.through.is_empty()));
    assert_eq!(
        rows[0].joins,
        Vec::<usize>::new(),
        "the newest commit has no line from above"
    );
    assert_eq!(rows[1].joins, vec![0]);
    assert_eq!(rows[0].parents, vec![0]);
    assert_eq!(
        rows[2].parents,
        Vec::<usize>::new(),
        "the first commit has no parents"
    );
}

#[test]
fn two_branches_meet_at_the_shared_ancestor() {
    // feature (f2, f1) and main (m1) both branch off from base.
    let rows = layout(&[
        commit("f2", &["f1"]),
        commit("m1", &["base"]),
        commit("f1", &["base"]),
        commit("base", &[]),
    ]);
    assert_eq!(rows[0].lane, 0);
    assert_eq!(rows[1].lane, 1, "main gets its own column next to feature");
    assert_eq!(rows[1].through, vec![0], "the feature line passes through");
    assert_eq!(rows[2].lane, 0);
    assert_eq!(
        rows[2].parents,
        vec![1],
        "feature joins the column already waiting for base"
    );
    assert_eq!(rows[3].lane, 1);
    assert_eq!(rows[3].joins, vec![1]);
    assert!(rows[3].through.is_empty());
}

#[test]
fn merge_opens_a_second_column_that_closes_later() {
    let rows = layout(&[
        commit("merge", &["m1", "f1"]),
        commit("m1", &["base"]),
        commit("f1", &["base"]),
        commit("base", &[]),
    ]);
    assert_eq!(rows[0].parents, vec![0, 1]);
    assert_eq!(rows[1].lane, 0);
    assert_eq!(rows[1].through, vec![1]);
    assert_eq!(rows[2].lane, 1);
    assert_eq!(rows[2].parents, vec![0], "f1 joins the column of main");
    assert_eq!(rows[3].joins, vec![0]);
}

#[test]
fn freed_column_is_reused() {
    let rows = layout(&[
        commit("a2", &["a1"]),
        commit("b1", &["a1"]),
        commit("a1", &["root"]),
        commit("c1", &["root"]),
        commit("root", &[]),
    ]);
    assert_eq!(rows[1].lane, 1);
    assert_eq!(
        rows[1].parents,
        vec![0],
        "b1 joins the column already waiting for a1"
    );
    assert_eq!(rows[2].joins, vec![0]);
    assert!(rows[2].through.is_empty(), "the column of b1 is free again");
    assert_eq!(rows[3].lane, 1, "c1 takes the column that was freed");
    assert_eq!(rows[4].joins, vec![0]);
}
