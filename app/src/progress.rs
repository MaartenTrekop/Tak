//! Passes the progress of slow actions on to the UI as `git-progress` events.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::Serialize;
use tak::git::progress::{report_to, Progress};
use tauri::{AppHandle, Emitter};

/// More often than this is not visible anyway and only keeps the UI busy.
const MIN_GAP: Duration = Duration::from_millis(80);

/// One event for the UI. `step` is a fixed English sentence that the UI translates,
/// with the values for its placeholders in `args`.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressEvent {
    step: Option<&'static str>,
    args: BTreeMap<&'static str, String>,
    phase: Option<String>,
    percent: Option<u8>,
}

/// Runs `f` and sends everything the git layer reports meanwhile to the UI.
/// Steps always go through; percentages at most every `MIN_GAP`, except 100%.
pub fn with_progress<R>(app: &AppHandle, f: impl FnOnce() -> R) -> R {
    let app = app.clone();
    let last = Cell::new(None::<Instant>);
    report_to(
        move |p| {
            let event = match p {
                Progress::Step { key, args } => ProgressEvent {
                    step: Some(*key),
                    args: args.iter().cloned().collect(),
                    phase: None,
                    percent: None,
                },
                Progress::Transfer { phase, percent } => {
                    let now = Instant::now();
                    let recent = last.get().is_some_and(|t| now - t < MIN_GAP);
                    if recent && *percent != Some(100) {
                        return;
                    }
                    last.set(Some(now));
                    ProgressEvent {
                        step: None,
                        args: BTreeMap::new(),
                        phase: Some(phase.clone()),
                        percent: *percent,
                    }
                }
            };
            let _ = app.emit("git-progress", event);
        },
        f,
    )
}
