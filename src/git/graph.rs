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
mod tests;
