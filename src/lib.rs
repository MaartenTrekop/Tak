//! Tak: a git client that calls the `git` CLI instead of reimplementing git.

pub mod accounts;
#[cfg(feature = "azure")]
pub mod azure;
pub mod git;
#[cfg(feature = "github")]
pub mod github;
#[cfg(all(feature = "azure", feature = "github"))]
pub mod links;
pub mod rules;
#[cfg(feature = "terminal")]
pub mod terminal;
