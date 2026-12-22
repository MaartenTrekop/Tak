//! Running git: without a shell, without prompts and with a fixed language.

use std::path::Path;
use std::process::{Command, Stdio};

use super::progress;
use super::{GitError, Result};

/// Prepares a git process; the only place that starts one.
fn git() -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new("git");
    // From a program with a window, Windows would briefly show a black console
    // window for every git call. This flag prevents that.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    // An AppImage brings its own libraries. git and its helpers (ssh, a credential helper)
    // are programs of the system and need the ones of the system.
    #[cfg(target_os = "linux")]
    if std::env::var_os("APPIMAGE").is_some() {
        command.env_remove("LD_LIBRARY_PATH");
    }
    command
}

pub(super) fn run_in(dir: &Path, args: &[&str]) -> Result<String> {
    run(Some(dir), args, &[])
}

/// Like `run_in`, but the output exactly as git gives it: the content of a file does not
/// have to be UTF-8.
pub(super) fn run_bytes_in(dir: &Path, args: &[&str]) -> Result<Vec<u8>> {
    output_of(Some(dir), args, &[])
}

/// Like `run_in`, with extra environment variables. Used to hand git a setting
/// that must not show up in the process list, such as an authorization header.
pub(super) fn run_in_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<String> {
    run(Some(dir), args, env)
}

/// Runs git without a repository, for example for `git config --file`.
pub(crate) fn run_plain(args: &[&str]) -> Result<String> {
    run(None, args, &[])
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
    let mut command = git();
    command.envs(env.iter().copied());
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

fn run(dir: Option<&Path>, args: &[&str], env: &[(&str, &str)]) -> Result<String> {
    if progress::listening() {
        if let Some((key, values)) = network_step(args) {
            let named: Vec<(&'static str, &str)> =
                values.iter().map(|(k, v)| (*k, v.as_str())).collect();
            progress::step(key, &named);
            return run_with_progress(dir, args, env);
        }
    }
    Ok(String::from_utf8_lossy(&output_of(dir, args, env)?).into_owned())
}

fn output_of(dir: Option<&Path>, args: &[&str], env: &[(&str, &str)]) -> Result<Vec<u8>> {
    let mut command = git();
    if let Some(dir) = dir {
        command.arg("-C").arg(dir);
    }
    let output = command
        .envs(env.iter().copied())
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
    Ok(output.stdout)
}

/// The git command in `args` (after settings like `-c key=value`) and the values after it
/// that are not options.
fn command_of<'a>(args: &[&'a str]) -> Option<(&'a str, Vec<&'a str>)> {
    let mut rest = args.iter().copied();
    let command = loop {
        match rest.next()? {
            "-c" => {
                rest.next()?;
            }
            a if a.starts_with('-') => {}
            a => break a,
        }
    };
    let positional = rest.filter(|a| !a.starts_with('-')).collect();
    Some((command, positional))
}

/// For commands that talk to a remote: which step to report.
fn network_step(args: &[&str]) -> Option<(&'static str, Vec<(&'static str, String)>)> {
    let (command, positional) = command_of(args)?;
    let branch = |p: Option<&&str>| {
        p.map(|b| {
            let b = b.rsplit_once(':').map_or(*b, |(_, to)| to);
            b.strip_prefix("refs/heads/").unwrap_or(b).to_string()
        })
    };
    match command {
        "fetch" => Some(("Fetching from the remotes", vec![])),
        "clone" => Some(("Downloading the repository", vec![])),
        "push" => match (positional.first(), branch(positional.get(1))) {
            (Some(remote), Some(name)) if args.contains(&"--delete") => Some((
                "Deleting {name} on {remote}",
                vec![("name", name), ("remote", remote.to_string())],
            )),
            (Some(remote), Some(name)) => Some((
                "Pushing {name} to {remote}",
                vec![("name", name), ("remote", remote.to_string())],
            )),
            _ => Some(("Pushing to the remote", vec![])),
        },
        _ => None,
    }
}

/// Like `run`, but with `--progress` instead of `--quiet`: git's progress lines are
/// passed on to the progress sink while the command runs. They are left out of the
/// error text, so an error reads the same as without progress.
fn run_with_progress(dir: Option<&Path>, args: &[&str], env: &[(&str, &str)]) -> Result<String> {
    use std::io::Read;

    let (command, _) = command_of(args).unwrap_or_default();
    let mut adjusted: Vec<&str> = Vec::with_capacity(args.len() + 1);
    let mut added = false;
    for arg in args {
        if *arg == "--quiet" {
            continue;
        }
        adjusted.push(arg);
        if !added && *arg == command {
            adjusted.push("--progress");
            added = true;
        }
    }

    let mut cmd = git();
    if let Some(dir) = dir {
        cmd.arg("-C").arg(dir);
    }
    let mut child = cmd
        .envs(env.iter().copied())
        .args(["-c", "core.quotepath=false"])
        .args(&adjusted)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(GitError::Spawn)?;

    // Read stdout on its own thread, so a full pipe never blocks git.
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.read_to_end(&mut out);
        out
    });

    // git rewrites a progress line with \r and ends it with \n; both end a line here.
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let mut kept = String::new();
    let mut line = Vec::new();
    let mut buf = [0u8; 4096];
    let mut last: Option<progress::Progress> = None;
    let mut finish = |line: &mut Vec<u8>, kept: &mut String| {
        let text = String::from_utf8_lossy(line).into_owned();
        line.clear();
        match progress::parse_line(&text) {
            Some(p) => {
                if last.as_ref() != Some(&p) {
                    progress::report(p.clone());
                    last = Some(p);
                }
            }
            None if !text.trim().is_empty() => {
                kept.push_str(text.trim_end());
                kept.push('\n');
            }
            None => {}
        }
    };
    loop {
        let n = stderr.read(&mut buf).map_err(GitError::Spawn)?;
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            if b == b'\r' || b == b'\n' {
                finish(&mut line, &mut kept);
            } else {
                line.push(b);
            }
        }
    }
    finish(&mut line, &mut kept);

    let status = child.wait().map_err(GitError::Spawn)?;
    let out = String::from_utf8_lossy(&reader.join().unwrap_or_default()).into_owned();
    if !status.success() {
        return Err(GitError::Failed {
            args: args.iter().map(|a| a.to_string()).collect(),
            code: status.code(),
            stderr: kept,
            stdout: out,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(args: &[&str]) -> Option<(&'static str, Vec<(&'static str, String)>)> {
        network_step(args)
    }

    #[test]
    fn names_the_network_step() {
        assert_eq!(
            step(&["fetch", "--all", "--prune", "--quiet"]).unwrap().0,
            "Fetching from the remotes"
        );
        assert_eq!(
            step(&[
                "-c",
                "core.sshCommand=ssh -i k",
                "clone",
                "--quiet",
                "--",
                "u",
                "n"
            ])
            .unwrap()
            .0,
            "Downloading the repository"
        );
        assert_eq!(
            step(&["push", "--quiet"]).unwrap().0,
            "Pushing to the remote"
        );
        assert_eq!(
            step(&["push", "--quiet", "--set-upstream", "origin", "feature/a"]).unwrap(),
            (
                "Pushing {name} to {remote}",
                vec![("name", "feature/a".into()), ("remote", "origin".into())]
            )
        );
        assert_eq!(
            step(&[
                "push",
                "--quiet",
                "--force-with-lease=refs/heads/x:abc",
                "origin",
                "HEAD:refs/heads/x"
            ])
            .unwrap()
            .1,
            vec![("name", "x".into()), ("remote", "origin".into())]
        );
        assert_eq!(
            step(&["push", "--quiet", "origin", "--delete", "old"])
                .unwrap()
                .0,
            "Deleting {name} on {remote}"
        );
        assert_eq!(step(&["stash", "push", "--quiet"]), None);
        assert_eq!(step(&["status"]), None);
    }
}
