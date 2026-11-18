//! Git uitvoeren: zonder shell, zonder prompts en met een vaste taal.

use std::path::Path;
use std::process::{Command, Stdio};

use super::{GitError, Result};

pub(super) fn run_in(dir: &Path, args: &[&str]) -> Result<String> {
    run(Some(dir), args)
}

/// Voert git uit zonder repository, bijvoorbeeld voor `git config --file`.
pub(crate) fn run_plain(args: &[&str]) -> Result<String> {
    run(None, args)
}

/// Maakt van "sleutel bestaat niet" (foutcode `code`) een `None` in plaats van een fout.
pub(crate) fn absent_on(code: i32, result: Result<String>) -> Result<Option<String>> {
    match result {
        Ok(out) => Ok(Some(out)),
        Err(GitError::Failed { code: Some(c), .. }) if c == code => Ok(None),
        Err(e) => Err(e),
    }
}

/// Voert git uit in een repository en stuurt `input` naar de standaardinvoer,
/// bijvoorbeeld een patch voor `git apply`.
pub(crate) fn run_input(dir: &Path, args: &[&str], input: &[u8]) -> Result<String> {
    run_env_input(dir, args, &[], input)
}

/// Als `run_input`, met extra omgevingsvariabelen (bijvoorbeeld de auteur voor commit-tree).
pub(crate) fn run_env_input(
    dir: &Path,
    args: &[&str],
    env: &[(&str, &str)],
    input: &[u8],
) -> Result<String> {
    use std::io::Write;
    let mut command = Command::new("git");
    command.envs(env.iter().copied());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .arg("-C")
        .arg(dir)
        .args(["-c", "core.quotepath=false"])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(GitError::Spawn)?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input).map_err(GitError::Spawn)?;
    }
    let output = child.wait_with_output().map_err(GitError::Spawn)?;
    if !output.status.success() {
        return Err(GitError::Failed {
            args: args.iter().map(|a| a.to_string()).collect(),
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn run(dir: Option<&Path>, args: &[&str]) -> Result<String> {
    let mut command = Command::new("git");
    // Vanuit een programma met een venster zou Windows voor elke git-aanroep
    // kort een zwart consolevenster tonen. Deze vlag voorkomt dat.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    if let Some(dir) = dir {
        command.arg("-C").arg(dir);
    }
    let output = command
        // Paden met niet-ASCII-tekens ongewijzigd teruggeven in plaats van als \303\251.
        .args(["-c", "core.quotepath=false"])
        .args(args)
        // Nooit op invoer wachten: een leeslaag mag niet blijven hangen op een wachtwoordvraag.
        .env("GIT_TERMINAL_PROMPT", "0")
        // Vaste taal, zodat teksten als "ahead 2, behind 3" niet vertaald worden.
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(GitError::Spawn)?;

    if !output.status.success() {
        return Err(GitError::Failed {
            args: args.iter().map(|a| a.to_string()).collect(),
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
