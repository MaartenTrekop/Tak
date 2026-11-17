//! Tak: een git client die de `git` CLI aanroept in plaats van git opnieuw te implementeren.

pub mod accounts;
pub mod git;
#[cfg(feature = "github")]
pub mod github;
pub mod rules;
#[cfg(feature = "terminal")]
pub mod terminal;
