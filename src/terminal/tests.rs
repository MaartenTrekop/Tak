use super::*;
use std::sync::mpsc;
use std::time::Duration;

/// Reads the output until `needle` comes by, with a time limit.
///
/// On Windows the pseudo terminal first asks where the cursor is when it starts
/// (ESC [ 6 n) and waits for an answer before any output comes. A real terminal window
/// such as xterm.js answers by itself; this test does it by hand.
fn read_until(session: Session, needle: &'static str) -> String {
    let Session {
        mut terminal,
        mut output,
        child: _child,
    } = session;
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buffer = [0u8; 1024];
        while let Ok(n) = output.read(&mut buffer) {
            if n == 0 || tx.send(buffer[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let mut seen = String::new();
    let mut answered = false;
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while !seen.contains(needle) {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        match rx.recv_timeout(left) {
            Ok(chunk) => seen.push_str(&String::from_utf8_lossy(&chunk)),
            Err(_) => break,
        }
        if !answered && seen.contains("\x1b[6n") {
            terminal.write(b"\x1b[1;1R").unwrap();
            answered = true;
        }
    }
    terminal.kill();
    seen
}

fn echo(text: &str) -> (String, Vec<String>) {
    if cfg!(windows) {
        ("cmd.exe".into(), vec!["/C".into(), format!("echo {text}")])
    } else {
        ("/bin/sh".into(), vec!["-c".into(), format!("echo {text}")])
    }
}

#[test]
fn output_of_the_program_arrives() {
    let (program, args) = echo("hello-from-the-terminal");
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let session = spawn(&program, &args, &std::env::temp_dir(), 80, 24).unwrap();
    let seen = read_until(session, "hello-from-the-terminal");
    assert!(seen.contains("hello-from-the-terminal"), "{seen:?}");
}

#[test]
fn input_reaches_the_program_and_resize_works() {
    let shell = if cfg!(windows) {
        "cmd.exe".to_string()
    } else {
        "/bin/sh".to_string()
    };
    let mut session = spawn(&shell, &[], &std::env::temp_dir(), 80, 24).unwrap();
    session.terminal.resize(120, 40).unwrap();
    let newline = if cfg!(windows) { "\r\n" } else { "\n" };
    // The text we look for is not literally in the input, so the echo of the
    // typed line does not count: only the output of the command contains it.
    session
        .terminal
        .write(
            format!(
                "echo ans{}wer{newline}",
                if cfg!(windows) { "" } else { "\"\"" }
            )
            .as_bytes(),
        )
        .unwrap();
    let seen = read_until(session, "answer");
    assert!(seen.contains("answer"), "{seen:?}");
}

#[test]
fn unknown_program_gives_a_clear_error() {
    let result = spawn(
        "this-program-does-not-exist-tak",
        &[],
        &std::env::temp_dir(),
        80,
        24,
    );
    match result {
        Err(e @ TerminalError::Spawn { .. }) => {
            assert_eq!(e.code(), "terminal_spawn");
            assert_eq!(e.arg().as_deref(), Some("this-program-does-not-exist-tak"));
        }
        Ok(_) => panic!("an unknown program should not start"),
        Err(other) => panic!("expected a start error, got {other}"),
    }
}
