//! Running git: without a shell, without prompts and with a fixed language.

use std::path::Path;
use std::process::{Command, Stdio};

use super::{GitError, Result};

pub(super) fn run_in(dir: &Path, args: &[&str]) -> Result<String> {
    run(Some(dir), args)
}

/// Runs git without a repository, for example for `git config --file`.
pub(crate) fn run_plain(args: &[&str]) -> Result<String> {
    run(None, args)
}

/// Turns "key does not exist" (exit code `code`) into `None` instead of an error.
pub(crate) fn absent_on(code: i32, result: Result<String>) -> Result<Option<String>> {
    match result {
        Ok(out) => Ok(Some(out)),
        Err(GitError::Failed { code: Some(c), .. }) if c == code => Ok(None),
        Err(e) => Err(e),
    }
}

/// Runs git in a repository and sends `input` to standard input,
/// for example a patch for `git apply`.
pub(crate) fn run_input(dir: &Path, args: &[&str], input: &[u8]) -> Result<String> {
    run_env_input(dir, args, &[], input)
}

/// Like `run_input`, with extra environment variables (for example the author for commit-tree).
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
    // From a program with a window, Windows would briefly show a black console
    // window for every git call. This flag prevents that.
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
        // Return paths with non-ASCII characters unchanged instead of as \303\251.
        .args(["-c", "core.quotepath=false"])
        .args(args)
        // Never wait for input: a read layer must not hang on a password prompt.
        .env("GIT_TERMINAL_PROMPT", "0")
        // Fixed language, so texts like "ahead 2, behind 3" are not translated.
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
