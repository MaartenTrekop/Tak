//! Progress of slow actions, for whoever wants to show it.
//!
//! The git layer reports two things:
//! - a [`Progress::Step`] when a new part of an action starts, such as pushing to a remote
//!   or updating one branch in a rule;
//! - a [`Progress::Transfer`] while git sends or receives objects, with the phase
//!   ("Writing objects") and, where git knows it, a percentage.
//!
//! Nothing is reported unless the caller installs a sink with [`report_to`]. The sink
//! belongs to the current thread, so two actions on different threads never mix.

use std::cell::RefCell;
use std::rc::Rc;

/// One message about the action in progress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    /// A new part of the action starts. `key` is a fixed English sentence with
    /// `{name}` placeholders, filled in from `args`; the UI translates it.
    Step {
        key: &'static str,
        args: Vec<(&'static str, String)>,
    },
    /// How far git is with sending or receiving: the phase as git names it
    /// ("Counting objects", "Writing objects", …) and the percentage if git gives one.
    Transfer { phase: String, percent: Option<u8> },
}

type Sink = Rc<dyn Fn(&Progress)>;

thread_local! {
    static SINK: RefCell<Option<Sink>> = const { RefCell::new(None) };
}

/// Puts the previous sink back, also when `f` panics.
struct Restore(Option<Sink>);

impl Drop for Restore {
    fn drop(&mut self) {
        let previous = self.0.take();
        SINK.with(|s| *s.borrow_mut() = previous);
    }
}

/// Runs `f`; everything the git layer reports meanwhile on this thread goes to `sink`.
pub fn report_to<R>(sink: impl Fn(&Progress) + 'static, f: impl FnOnce() -> R) -> R {
    let previous = SINK.with(|s| s.borrow_mut().replace(Rc::new(sink)));
    let _restore = Restore(previous);
    f()
}

/// Whether someone is listening on this thread. Without a listener git keeps running quietly.
pub(crate) fn listening() -> bool {
    SINK.with(|s| s.borrow().is_some())
}

pub(crate) fn report(progress: Progress) {
    // Clone the sink first, so the sink itself may run git without a double borrow.
    let sink = SINK.with(|s| s.borrow().clone());
    if let Some(sink) = sink {
        sink(&progress);
    }
}

/// Reports the start of a new part of the action.
pub(crate) fn step(key: &'static str, args: &[(&'static str, &str)]) {
    if listening() {
        report(Progress::Step {
            key,
            args: args.iter().map(|(k, v)| (*k, v.to_string())).collect(),
        });
    }
}

/// Reads one progress line from git, such as
/// `remote: Counting objects:  45% (9/20)` or `Writing objects: 100% (3/3), 1.2 KiB | 1.2 MiB/s, done.`
/// Lines that are not about progress give `None`.
pub(crate) fn parse_line(line: &str) -> Option<Progress> {
    let line = line.trim();
    let line = line.strip_prefix("remote:").map(str::trim).unwrap_or(line);
    let (phase, rest) = line.split_once(':')?;
    let phase = phase.trim();
    // Only known phases; this skips lines like "To https://…", hints and messages
    // from the server ("remote: Create a pull request for …").
    if !PHASES.contains(&phase) {
        return None;
    }
    let rest = rest.trim_start();
    let percent = rest
        .split_once('%')
        .and_then(|(n, _)| n.trim().parse::<u8>().ok())
        .filter(|p| *p <= 100);
    Some(Progress::Transfer {
        phase: phase.to_string(),
        percent,
    })
}

/// The phases git reports while transferring (with LC_ALL=C).
const PHASES: &[&str] = &[
    "Enumerating objects",
    "Counting objects",
    "Compressing objects",
    "Writing objects",
    "Receiving objects",
    "Resolving deltas",
    "Updating files",
    "Checking connectivity",
    "Finding sources",
];

#[cfg(test)]
mod tests;
