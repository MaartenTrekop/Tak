//! Layout of the commit graph: which column each commit is in and which lines run where.
//!
//! The list goes from new to old. A column ("lane") remembers which commit it is
//! waiting for; when that commit comes along, the line ends there and lines continue
//! to the parents.

use super::Commit;

/// The drawing of one row in the commit list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GraphRow {
    /// Column of the commit itself.
    pub lane: usize,
    /// Columns whose line from above ends in this commit.
    pub joins: Vec<usize>,
    /// Columns whose line only passes through this row.
    pub through: Vec<usize>,
    /// Columns the lines to the parents go to.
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
        // A commit nobody was waiting for is the tip of a new branch.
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
                // Another column is already waiting for this parent: the line joins it.
                Some(i) => i,
                // The first parent continues the own column; a merge parent gets a free column.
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
