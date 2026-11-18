use super::*;
use std::sync::mpsc;
use std::time::Duration;

/// Leest de uitvoer tot `needle` voorbij komt, met een tijdslimiet.
///
/// Op Windows vraagt de pseudo-terminal bij het starten eerst waar de cursor staat
/// (ESC [ 6 n) en wacht op antwoord voordat er uitvoer komt. Een echt terminalvenster
/// zoals xterm.js antwoordt vanzelf; deze test doet dat hier met de hand.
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
fn uitvoer_van_het_programma_komt_binnen() {
    let (program, args) = echo("hallo-uit-de-terminal");
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let session = spawn(&program, &args, &std::env::temp_dir(), 80, 24).unwrap();
    let seen = read_until(session, "hallo-uit-de-terminal");
    assert!(seen.contains("hallo-uit-de-terminal"), "{seen:?}");
}

#[test]
fn invoer_bereikt_het_programma_en_formaat_wijzigen_werkt() {
    let shell = if cfg!(windows) {
        "cmd.exe".to_string()
    } else {
        "/bin/sh".to_string()
    };
    let mut session = spawn(&shell, &[], &std::env::temp_dir(), 80, 24).unwrap();
    session.terminal.resize(120, 40).unwrap();
    let newline = if cfg!(windows) { "\r\n" } else { "\n" };
    // De tekst die we zoeken staat niet letterlijk in de invoer, zodat de echo van de
    // getypte regel niet meetelt: alleen de uitvoer van het commando bevat hem.
    session
        .terminal
        .write(
            format!(
                "echo ant{}woord{newline}",
                if cfg!(windows) { "" } else { "\"\"" }
            )
            .as_bytes(),
        )
        .unwrap();
    let seen = read_until(session, "antwoord");
    assert!(seen.contains("antwoord"), "{seen:?}");
}

#[test]
fn onbekend_programma_geeft_een_duidelijke_fout() {
    let result = spawn(
        "dit-programma-bestaat-niet-tak",
        &[],
        &std::env::temp_dir(),
        80,
        24,
    );
    match result {
        Err(e @ TerminalError::Spawn { .. }) => {
            assert_eq!(e.code(), "terminal_spawn");
            assert_eq!(e.arg().as_deref(), Some("dit-programma-bestaat-niet-tak"));
        }
        Ok(_) => panic!("een onbekend programma hoort niet te starten"),
        Err(other) => panic!("verwachtte een startfout, kreeg {other}"),
    }
}
