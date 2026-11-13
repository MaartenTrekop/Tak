//! Indeling van de commit-graph: in welke kolom staat elke commit en welke lijnen lopen er.
//!
//! De lijst is van nieuw naar oud. Een kolom ("lane") onthoudt op welke commit hij
//! wacht; komt die commit langs, dan eindigt de lijn daar en gaan er lijnen verder
//! naar de ouders.

use super::Commit;

/// De tekening van één rij in de commitlijst.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GraphRow {
    /// Kolom van de commit zelf.
    pub lane: usize,
    /// Kolommen waarvan de lijn van boven in deze commit uitkomt.
    pub joins: Vec<usize>,
    /// Kolommen waarvan de lijn deze rij alleen passeert.
    pub through: Vec<usize>,
    /// Kolommen waar de lijnen naar de ouders naartoe gaan.
    pub parents: Vec<usize>,
}

fn free_lane(lanes: &mut Vec<Option<String>>) -> usize {
    match lanes.iter().position(Option::is_none) {
        Some(i) => i,
        None => {
            lanes.push(None);
            lanes.len() - 1
        }
    }
}

pub fn layout(commits: &[Commit]) -> Vec<GraphRow> {
    let mut lanes: Vec<Option<String>> = Vec::new();
    let mut rows = Vec::with_capacity(commits.len());

    for commit in commits {
        let joins: Vec<usize> = lanes
            .iter()
            .enumerate()
            .filter(|(_, l)| l.as_deref() == Some(commit.id.as_str()))
            .map(|(i, _)| i)
            .collect();
        let through: Vec<usize> = lanes
            .iter()
            .enumerate()
            .filter(|(i, l)| l.is_some() && !joins.contains(i))
            .map(|(i, _)| i)
            .collect();
        for &i in &joins {
            lanes[i] = None;
        }
        // Een commit waar niemand op wachtte is de punt van een nieuwe branch.
        let lane = joins
            .first()
            .copied()
            .unwrap_or_else(|| free_lane(&mut lanes));

        let mut parents = Vec::with_capacity(commit.parents.len());
        for (n, parent) in commit.parents.iter().enumerate() {
            let existing = lanes
                .iter()
                .position(|l| l.as_deref() == Some(parent.as_str()));
            let target = match existing {
                // Een andere kolom wacht al op deze ouder: de lijn sluit daarop aan.
                Some(i) => i,
                // De eerste ouder zet de eigen kolom voort; een merge-ouder krijgt een vrije kolom.
                None => {
                    let i = if n == 0 { lane } else { free_lane(&mut lanes) };
                    lanes[i] = Some(parent.clone());
                    i
                }
            };
            parents.push(target);
        }
        while lanes.last().is_some_and(Option::is_none) {
            lanes.pop();
        }
        rows.push(GraphRow {
            lane,
            joins,
            through,
            parents,
        });
    }
    rows
}

#[cfg(test)]
mod tests {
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
}
