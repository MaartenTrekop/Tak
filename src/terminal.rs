//! Een programma in een pseudo-terminal, voor de ingebouwde terminal van het venster.
//!
//! Hier draait lazygit (of een shell) alsof het in een echt terminalvenster staat.
//! Deze module weet niets van het scherm: ze levert de uitvoer als bytes en neemt
//! toetsaanslagen als bytes aan.

use std::fmt;
use std::io::{Read, Write};
use std::path::Path;

use portable_pty::{native_pty_system, Child, ChildKiller, CommandBuilder, MasterPty, PtySize};

#[derive(Debug)]
pub enum TerminalError {
    /// De pseudo-terminal kon niet worden aangemaakt.
    Pty(String),
    /// Het programma kon niet worden gestart, meestal omdat het niet geïnstalleerd is.
    Spawn { program: String, reason: String },
    /// Schrijven naar of het formaat wijzigen van de terminal mislukte.
    Io(String),
}

impl TerminalError {
    pub fn code(&self) -> &'static str {
        match self {
            TerminalError::Pty(_) => "terminal_pty",
            TerminalError::Spawn { .. } => "terminal_spawn",
            TerminalError::Io(_) => "terminal_io",
        }
    }

    pub fn arg(&self) -> Option<String> {
        match self {
            TerminalError::Spawn { program, .. } => Some(program.clone()),
            _ => None,
        }
    }
}

impl fmt::Display for TerminalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TerminalError::Pty(e) => write!(f, "could not create a terminal: {e}"),
            TerminalError::Spawn { program, reason } => {
                write!(f, "could not start {program}: {reason}")
            }
            TerminalError::Io(e) => write!(f, "terminal error: {e}"),
        }
    }
}

impl std::error::Error for TerminalError {}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows: rows.max(2),
        cols: cols.max(2),
        pixel_width: 0,
        pixel_height: 0,
    }
}

/// De shell die bij het systeem hoort.
pub fn default_shell() -> String {
    if cfg!(windows) {
        "powershell.exe".to_string()
    } else {
        std::env::var("SHELL")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "/bin/sh".to_string())
    }
}

/// De kant van de terminal waar het scherm tegen praat: schrijven, formaat en stoppen.
pub struct Terminal {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
}

/// Een gestart programma: de bedienkant, de uitvoer om te lezen en het proces om op te wachten.
pub struct Session {
    pub terminal: Terminal,
    pub output: Box<dyn Read + Send>,
    pub child: Box<dyn Child + Send + Sync>,
}

/// Start `program` in een pseudo-terminal, in de map `dir`.
pub fn spawn(
    program: &str,
    args: &[&str],
    dir: &Path,
    cols: u16,
    rows: u16,
) -> Result<Session, TerminalError> {
    let pair = native_pty_system()
        .openpty(size(cols, rows))
        .map_err(|e| TerminalError::Pty(e.to_string()))?;
    let mut command = CommandBuilder::new(program);
    command.args(args);
    command.cwd(dir);
    // Programma's als lazygit kijken hiernaar om kleuren en toetsen goed te kiezen.
    command.env("TERM", "xterm-256color");
    let child = pair
        .slave
        .spawn_command(command)
        .map_err(|e| TerminalError::Spawn {
            program: program.to_string(),
            reason: e.to_string(),
        })?;
    // De terminal-kant van het kind is niet meer nodig; openhouden zou het einde van de uitvoer verbergen.
    drop(pair.slave);
    let output = pair
        .master
        .try_clone_reader()
        .map_err(|e| TerminalError::Pty(e.to_string()))?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|e| TerminalError::Pty(e.to_string()))?;
    let killer = child.clone_killer();
    Ok(Session {
        terminal: Terminal {
            master: pair.master,
            writer,
            killer,
        },
        output,
        child,
    })
}

impl Terminal {
    /// Stuurt toetsaanslagen naar het programma.
    pub fn write(&mut self, data: &[u8]) -> Result<(), TerminalError> {
        self.writer
            .write_all(data)
            .and_then(|()| self.writer.flush())
            .map_err(|e| TerminalError::Io(e.to_string()))
    }

    /// Past het formaat aan, zodat het programma zijn scherm opnieuw indeelt.
    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), TerminalError> {
        self.master
            .resize(size(cols, rows))
            .map_err(|e| TerminalError::Io(e.to_string()))
    }

    /// Stopt het programma. Een al gestopt programma is geen fout.
    pub fn kill(&mut self) {
        let _ = self.killer.kill();
    }
}

#[cfg(test)]
mod tests {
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
}
