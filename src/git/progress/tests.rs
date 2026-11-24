use std::cell::RefCell;
use std::rc::Rc;

use super::*;

fn transfer(phase: &str, percent: Option<u8>) -> Option<Progress> {
    Some(Progress::Transfer {
        phase: phase.to_string(),
        percent,
    })
}

#[test]
fn reads_local_and_remote_phases() {
    assert_eq!(
        parse_line("Writing objects:  45% (9/20), 1.2 KiB | 1.2 MiB/s"),
        transfer("Writing objects", Some(45))
    );
    assert_eq!(
        parse_line("remote: Counting objects: 100% (35/35), done.        "),
        transfer("Counting objects", Some(100))
    );
    assert_eq!(
        parse_line("remote: Enumerating objects: 35, done."),
        transfer("Enumerating objects", None)
    );
}

#[test]
fn skips_other_lines() {
    assert_eq!(parse_line("To https://github.com/a/b.git"), None);
    assert_eq!(parse_line(" * [new branch]      main -> main"), None);
    assert_eq!(
        parse_line("remote: Create a pull request for 'x': 50% done"),
        None
    );
    assert_eq!(parse_line("hint: Updates were rejected"), None);
    assert_eq!(parse_line(""), None);
}

#[test]
fn reports_only_with_a_sink_and_restores_the_previous_one() {
    assert!(!listening());
    step("Fetching", &[]); // no sink: nothing happens

    let seen = Rc::new(RefCell::new(Vec::new()));
    let outer = seen.clone();
    report_to(
        move |p| outer.borrow_mut().push(p.clone()),
        || {
            step("Pushing to {remote}", &[("remote", "origin")]);
            // A nested sink takes over and gives control back afterwards.
            report_to(|_| {}, || step("ignored", &[]));
            step("Fetching", &[]);
        },
    );
    assert!(!listening());
    assert_eq!(
        *seen.borrow(),
        vec![
            Progress::Step {
                key: "Pushing to {remote}",
                args: vec![("remote", "origin".to_string())]
            },
            Progress::Step {
                key: "Fetching",
                args: vec![]
            },
        ]
    );
}
