//! Tak: a git client that calls the `git` CLI instead of reimplementing git.

pub mod accounts;
#[cfg(feature = "azure")]
pub mod azure;
pub mod git;
#[cfg(feature = "github")]
pub mod github;
pub mod rules;
#[cfg(feature = "terminal")]
pub mod terminal;
