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
fn rechte_lijn_blijft_in_een_kolom() {
    let rows = layout(&[commit("c", &["b"]), commit("b", &["a"]), commit("a", &[])]);
    assert!(rows.iter().all(|r| r.lane == 0 && r.through.is_empty()));
    assert_eq!(
        rows[0].joins,
        Vec::<usize>::new(),
        "de nieuwste commit heeft geen lijn van boven"
    );
    assert_eq!(rows[1].joins, vec![0]);
    assert_eq!(rows[0].parents, vec![0]);
    assert_eq!(
        rows[2].parents,
        Vec::<usize>::new(),
        "de eerste commit heeft geen ouders"
    );
}

#[test]
fn twee_branches_komen_samen_bij_de_gedeelde_voorouder() {
    // feature (f2, f1) en main (m1) vertakken allebei vanaf basis.
    let rows = layout(&[
        commit("f2", &["f1"]),
        commit("m1", &["basis"]),
        commit("f1", &["basis"]),
        commit("basis", &[]),
    ]);
    assert_eq!(rows[0].lane, 0);
    assert_eq!(rows[1].lane, 1, "main krijgt een eigen kolom naast feature");
    assert_eq!(rows[1].through, vec![0], "de lijn van feature passeert");
    assert_eq!(rows[2].lane, 0);
    assert_eq!(
        rows[2].parents,
        vec![1],
        "feature sluit aan op de kolom die al op basis wacht"
    );
    assert_eq!(rows[3].lane, 1);
    assert_eq!(rows[3].joins, vec![1]);
    assert!(rows[3].through.is_empty());
}

#[test]
fn merge_opent_een_tweede_kolom_die_later_sluit() {
    let rows = layout(&[
        commit("merge", &["m1", "f1"]),
        commit("m1", &["basis"]),
        commit("f1", &["basis"]),
        commit("basis", &[]),
    ]);
    assert_eq!(rows[0].parents, vec![0, 1]);
    assert_eq!(rows[1].lane, 0);
    assert_eq!(rows[1].through, vec![1]);
    assert_eq!(rows[2].lane, 1);
    assert_eq!(
        rows[2].parents,
        vec![0],
        "f1 sluit aan op de kolom van main"
    );
    assert_eq!(rows[3].joins, vec![0]);
}

#[test]
fn vrijgekomen_kolom_wordt_hergebruikt() {
    let rows = layout(&[
        commit("a2", &["a1"]),
        commit("b1", &["a1"]),
        commit("a1", &["wortel"]),
        commit("c1", &["wortel"]),
        commit("wortel", &[]),
    ]);
    assert_eq!(rows[1].lane, 1);
    assert_eq!(
        rows[1].parents,
        vec![0],
        "b1 sluit aan op de kolom die al op a1 wacht"
    );
    assert_eq!(rows[2].joins, vec![0]);
    assert!(rows[2].through.is_empty(), "de kolom van b1 is weer vrij");
    assert_eq!(rows[3].lane, 1, "c1 neemt de kolom die vrijkwam");
    assert_eq!(rows[4].joins, vec![0]);
}
