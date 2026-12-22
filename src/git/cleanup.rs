//! Cleaning up commits (interactive rebase) without an editor.
//!
//! How it works:
//! 1. Tak first simulates the plan in the object database: per commit `git merge-tree
//!    --write-tree --merge-base=<parent> <new base> <commit>` and `git commit-tree` with the
//!    matching author and message. Branches, index and working tree stay untouched.
//!    This way it is known in advance whether there will be conflicts and what the files look like at the end.
//! 2. Without conflicts Tak moves the branch to the result in one step (`git reset --keep`).
//! 3. With conflicts Tak starts a real `git rebase -i` with a pre-written todo list.
//!    Messages are already baked into separate commit objects (`pick <new>`, `fixup -C`),
//!    so git never needs to open an editor.

use std::collections::{HashMap, HashSet};

use super::inspect::check_rev;
use super::manage::Outcome;
use super::{run_env_input, GitError, Refusal, Repo, Result};

fn refused(reason: Refusal) -> GitError {
    GitError::Refused(reason)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanupAction {
    Pick,
    Reword,
    /// Fold into the commit below (parent); the messages are combined.
    Squash,
    /// Fold into the commit below; this message is dropped.
    Fixup,
    Drop,
}

/// One line of the plan, from old to new.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupStep {
    pub id: String,
    pub action: CleanupAction,
    /// For the first commit of a group: the message of the resulting commit.
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupCommit {
    pub id: String,
    pub short_id: String,
    pub subject: String,
    pub message: String,
    pub author: String,
    pub time: i64,
    pub pushed: bool,
    /// A "fixup! …" or "squash! …" commit: the commit it belongs to.
    pub fixup_of: Option<String>,
    /// `true` for "squash! …" (combine messages), `false` for "fixup! …".
    pub squash: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupInfo {
    pub branch: String,
    /// The commit below the range; it stays as it is.
    pub base: String,
    pub tip: String,
    /// Newest first, as in the history.
    pub commits: Vec<CleanupCommit>,
    pub dirty: bool,
}

/// A commit as it will be after the cleanup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultCommit {
    pub subject: String,
    pub message: String,
    /// The original commits it contains; the first one is the base.
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupPreview {
    /// Newest first.
    pub result: Vec<ResultCommit>,
    /// The commit where a conflict is expected, with the files.
    pub conflict_at: Option<String>,
    pub conflict_files: Vec<String>,
    /// The files at the end are the same as now.
    pub same_files: bool,
    /// The plan changes something.
    pub changed: bool,
    /// Commits that were already pushed get rewritten.
    pub rewrites_pushed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CleanupResult {
    /// The branch points to the new result.
    Done { old_tip: String, new_tip: String },
    /// A rebase is in progress and waiting for conflicts to be resolved.
    Conflicts(Vec<String>),
}

struct Group<'a> {
    head: &'a CleanupStep,
    parts: Vec<&'a CleanupStep>,
}

struct Meta {
    message: String,
    author_name: String,
    author_email: String,
    author_date: String,
}

enum Sim {
    Done(String),
    Conflict { at: String, files: Vec<String> },
}

fn subject_of(message: &str) -> String {
    message.lines().next().unwrap_or("").trim().to_string()
}

fn clean_message(message: &str) -> String {
    format!("{}\n", message.trim_end())
}

fn groups(steps: &[CleanupStep]) -> Result<Vec<Group<'_>>> {
    let mut out: Vec<Group> = Vec::new();
    for step in steps {
        match step.action {
            CleanupAction::Drop => {}
            CleanupAction::Squash | CleanupAction::Fixup => match out.last_mut() {
                Some(g) => g.parts.push(step),
                None => return Err(refused(Refusal::BadPlan)),
            },
            CleanupAction::Pick | CleanupAction::Reword => out.push(Group {
                head: step,
                parts: Vec::new(),
            }),
        }
    }
    Ok(out)
}

impl Repo {
    /// The commits from `from` (inclusive) up to and including HEAD on the current branch.
    pub fn cleanup_info(&self, from: &str) -> Result<CleanupInfo> {
        check_rev(from)?;
        let branch = self.current_branch()?;
        let from = self.run(&["rev-parse", "--verify", &format!("{from}^{{commit}}")])?;
        let from = from.trim();
        let parents = self.parents_of(from)?;
        let base = parents
            .first()
            .cloned()
            .ok_or_else(|| refused(Refusal::RootCommit))?;
        if self
            .run_status(&["merge-base", "--is-ancestor", from, "HEAD"])?
            .0
            != 0
        {
            return Err(refused(Refusal::BadCommit(from.to_string())));
        }
        let tip = self.run(&["rev-parse", "HEAD"])?.trim().to_string();
        let range = format!("{base}..HEAD");
        for line in self.run(&["rev-list", "--parents", &range])?.lines() {
            if line.split_whitespace().count() > 2 {
                return Err(refused(Refusal::MergeInRange));
            }
        }
        let pushed: HashSet<String> = match self.status()?.upstream {
            Some(up) => self
                .run(&["rev-list", &format!("{base}..{up}")])
                .map(|out| out.lines().map(String::from).collect())
                .unwrap_or_default(),
            None => HashSet::new(),
        };
        let raw = self.run(&[
            "log",
            "--no-decorate",
            "--format=%H%x1f%h%x1f%an%x1f%at%x1f%B%x1e",
            &range,
        ])?;
        let mut commits: Vec<CleanupCommit> = Vec::new();
        for rec in raw.split('\u{1e}') {
            let rec = rec.trim_start_matches('\n');
            if rec.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = rec.splitn(5, '\u{1f}').collect();
            if f.len() < 5 {
                return Err(GitError::Parse(format!("log record: {rec}")));
            }
            let message = f[4].trim_end().to_string();
            commits.push(CleanupCommit {
                id: f[0].to_string(),
                short_id: f[1].to_string(),
                subject: subject_of(&message),
                message,
                author: f[2].to_string(),
                time: f[3].parse().unwrap_or(0),
                pushed: pushed.contains(f[0]),
                fixup_of: None,
                squash: false,
            });
        }
        // "fixup! X" and "squash! X" belong to the older commit with subject X (or id X).
        for i in 0..commits.len() {
            let subject = commits[i].subject.clone();
            let (rest, squash) = if let Some(r) = subject.strip_prefix("fixup! ") {
                (r, false)
            } else if let Some(r) = subject.strip_prefix("amend! ") {
                (r, false)
            } else if let Some(r) = subject.strip_prefix("squash! ") {
                (r, true)
            } else {
                continue;
            };
            let target = commits[i + 1..]
                .iter()
                .find(|c| c.subject == rest || (rest.len() >= 4 && c.id.starts_with(rest)))
                .map(|c| c.id.clone());
            if target.is_some() {
                commits[i].fixup_of = target;
                commits[i].squash = squash;
            }
        }
        let dirty = self.status()?.changes.iter().any(|c| {
            c.staged.is_some()
                || c.unstaged
                    .is_some_and(|k| !matches!(k, super::ChangeKind::Untracked))
        });
        Ok(CleanupInfo {
            branch,
            base,
            tip,
            commits,
            dirty,
        })
    }

    fn meta(&self, id: &str) -> Result<Meta> {
        let out = self.run(&[
            "show",
            "-s",
            "--format=%an%x1f%ae%x1f%ad%x1f%B",
            "--date=raw",
            id,
            "--",
        ])?;
        let f: Vec<&str> = out.splitn(4, '\u{1f}').collect();
        if f.len() < 4 {
            return Err(GitError::Parse(format!("commit {id}")));
        }
        Ok(Meta {
            author_name: f[0].to_string(),
            author_email: f[1].to_string(),
            author_date: format!("@{}", f[2].trim()),
            message: f[3].trim_end().to_string(),
        })
    }

    /// Creates a commit object without changing anything in branches or the working tree.
    fn make_commit(
        &self,
        tree: &str,
        parent: &str,
        author: &Meta,
        message: &str,
    ) -> Result<String> {
        let env = [
            ("GIT_AUTHOR_NAME", author.author_name.as_str()),
            ("GIT_AUTHOR_EMAIL", author.author_email.as_str()),
            ("GIT_AUTHOR_DATE", author.author_date.as_str()),
        ];
        let out = run_env_input(
            self.root(),
            &["commit-tree", tree, "-p", parent, "-F", "-"],
            &env,
            clean_message(message).as_bytes(),
        )?;
        Ok(out.trim().to_string())
    }

    pub(crate) fn tree_of(&self, rev: &str) -> Result<String> {
        Ok(self
            .run(&["rev-parse", &format!("{rev}^{{tree}}")])?
            .trim()
            .to_string())
    }

    /// Applies `commit` on top of `ours`: the new tree, or the files with conflicts.
    fn apply_on(
        &self,
        ours: &str,
        commit: &str,
    ) -> Result<std::result::Result<String, Vec<String>>> {
        let parent = self
            .parents_of(commit)?
            .first()
            .cloned()
            .ok_or_else(|| refused(Refusal::RootCommit))?;
        let merge_base = format!("--merge-base={parent}");
        let args = [
            "merge-tree",
            "--write-tree",
            "--name-only",
            "--no-messages",
            merge_base.as_str(),
            ours,
            commit,
        ];
        match self.run_status(&args)? {
            (0, out) => Ok(Ok(out.lines().next().unwrap_or("").trim().to_string())),
            (1, out) => Ok(Err(out
                .lines()
                .skip(1)
                .take_while(|l| !l.is_empty())
                .map(String::from)
                .collect())),
            (code, out) => Err(GitError::Failed {
                args: args.iter().map(|a| a.to_string()).collect(),
                code: Some(code),
                stderr: String::new(),
                stdout: out,
            }),
        }
    }

    fn group_message(&self, g: &Group, metas: &HashMap<String, Meta>) -> String {
        if let Some(m) = g.head.message.as_deref().filter(|m| !m.trim().is_empty()) {
            return m.trim_end().to_string();
        }
        let mut message = metas[&g.head.id].message.clone();
        for p in &g.parts {
            if p.action == CleanupAction::Squash {
                message.push_str("\n\n");
                message.push_str(&metas[&p.id].message);
            }
        }
        message
    }

    fn simulate(&self, base: &str, groups: &[Group], metas: &HashMap<String, Meta>) -> Result<Sim> {
        let mut cur = base.to_string();
        for g in groups {
            let mut ours = cur.clone();
            let mut tree = String::new();
            let members: Vec<&CleanupStep> = std::iter::once(g.head)
                .chain(g.parts.iter().copied())
                .collect();
            for (k, step) in members.iter().enumerate() {
                match self.apply_on(&ours, &step.id)? {
                    Ok(t) => tree = t,
                    Err(files) => {
                        return Ok(Sim::Conflict {
                            at: step.id.clone(),
                            files,
                        })
                    }
                }
                if k + 1 < members.len() {
                    ours = self.make_commit(&tree, &cur, &metas[&step.id], "tak")?;
                }
            }
            let message = self.group_message(g, metas);
            cur = self.make_commit(&tree, &cur, &metas[&g.head.id], &message)?;
        }
        Ok(Sim::Done(cur))
    }

    /// Checks the plan against the branch as it is now.
    fn check_plan(&self, base: &str, tip: &str, steps: &[CleanupStep]) -> Result<Vec<String>> {
        check_rev(base)?;
        check_rev(tip)?;
        for s in steps {
            check_rev(&s.id)?;
        }
        let head = self.run(&["rev-parse", "HEAD"])?.trim().to_string();
        if head != tip {
            return Err(refused(Refusal::PlanStale));
        }
        let range: Vec<String> = self
            .run(&[
                "rev-list",
                "--reverse",
                "--parents",
                &format!("{base}..{tip}"),
            ])?
            .lines()
            .map(|l| {
                let ids: Vec<&str> = l.split_whitespace().collect();
                if ids.len() > 2 {
                    Err(refused(Refusal::MergeInRange))
                } else {
                    Ok(ids[0].to_string())
                }
            })
            .collect::<Result<_>>()?;
        let mut planned: Vec<&str> = steps.iter().map(|s| s.id.as_str()).collect();
        let mut original: Vec<&str> = range.iter().map(String::as_str).collect();
        planned.sort_unstable();
        original.sort_unstable();
        if planned != original || range.is_empty() {
            return Err(refused(Refusal::BadPlan));
        }
        Ok(range)
    }

    /// What the plan produces, without changing anything.
    pub fn cleanup_preview(
        &self,
        base: &str,
        tip: &str,
        steps: &[CleanupStep],
    ) -> Result<CleanupPreview> {
        let range = self.check_plan(base, tip, steps)?;
        let groups = groups(steps)?;
        let metas: HashMap<String, Meta> = steps
            .iter()
            .map(|s| Ok((s.id.clone(), self.meta(&s.id)?)))
            .collect::<Result<_>>()?;
        // From where does something change? A commit also changes if something is folded into it.
        let joins_next = |i: usize| {
            steps
                .get(i + 1)
                .is_some_and(|n| matches!(n.action, CleanupAction::Squash | CleanupAction::Fixup))
        };
        let first_change = range
            .iter()
            .zip(steps)
            .enumerate()
            .position(|(i, (orig, s))| {
                *orig != s.id
                    || s.action != CleanupAction::Pick
                    || joins_next(i)
                    || s.message
                        .as_deref()
                        .is_some_and(|m| m.trim_end() != metas[&s.id].message)
            });
        let changed = first_change.is_some();
        let rewrites_pushed = match (first_change, self.status()?.upstream) {
            (Some(i), Some(up)) => range[i..].iter().any(|id| {
                self.run_status(&["merge-base", "--is-ancestor", id, &up])
                    .map(|(code, _)| code == 0)
                    .unwrap_or(false)
            }),
            _ => false,
        };
        let mut result: Vec<ResultCommit> = groups
            .iter()
            .map(|g| {
                let message = self.group_message(g, &metas);
                ResultCommit {
                    subject: subject_of(&message),
                    message,
                    ids: std::iter::once(g.head.id.clone())
                        .chain(g.parts.iter().map(|p| p.id.clone()))
                        .collect(),
                }
            })
            .collect();
        result.reverse();
        let (conflict_at, conflict_files, same_files) =
            match self.simulate(base, &groups, &metas)? {
                Sim::Done(new_tip) => (
                    None,
                    Vec::new(),
                    self.tree_of(&new_tip)? == self.tree_of(tip)?,
                ),
                Sim::Conflict { at, files } => {
                    let dropped = steps.iter().any(|s| s.action == CleanupAction::Drop);
                    (Some(at), files, !dropped)
                }
            };
        Ok(CleanupPreview {
            result,
            conflict_at,
            conflict_files,
            same_files,
            changed,
            rewrites_pushed,
        })
    }

    /// Runs the plan. Without conflicts in one step; otherwise via `git rebase -i`.
    pub fn cleanup_apply(
        &self,
        base: &str,
        tip: &str,
        steps: &[CleanupStep],
    ) -> Result<CleanupResult> {
        self.no_operation()?;
        self.current_branch()?;
        self.check_plan(base, tip, steps)?;
        let dirty = self.status()?.changes.iter().any(|c| {
            c.staged.is_some()
                || c.unstaged
                    .is_some_and(|k| !matches!(k, super::ChangeKind::Untracked))
        });
        if dirty {
            return Err(refused(Refusal::LocalChanges));
        }
        let groups = groups(steps)?;
        let metas: HashMap<String, Meta> = steps
            .iter()
            .map(|s| Ok((s.id.clone(), self.meta(&s.id)?)))
            .collect::<Result<_>>()?;
        match self.simulate(base, &groups, &metas)? {
            Sim::Done(new_tip) => {
                self.keeping_local(|| self.run(&["reset", "--keep", &new_tip]))?;
                Ok(CleanupResult::Done {
                    old_tip: tip.to_string(),
                    new_tip,
                })
            }
            Sim::Conflict { .. } => self.cleanup_with_rebase(base, tip, &groups, &metas),
        }
    }

    fn cleanup_with_rebase(
        &self,
        base: &str,
        tip: &str,
        groups: &[Group],
        metas: &HashMap<String, Meta>,
    ) -> Result<CleanupResult> {
        let mut todo = String::new();
        for g in groups {
            let message = self.group_message(g, metas);
            if g.parts.is_empty() {
                if message == metas[&g.head.id].message {
                    todo.push_str(&format!("pick {}\n", g.head.id));
                } else {
                    // Same change, new message: a separate commit object to pick.
                    let parent = self.parents_of(&g.head.id)?[0].clone();
                    let tree = self.tree_of(&g.head.id)?;
                    let renamed = self.make_commit(&tree, &parent, &metas[&g.head.id], &message)?;
                    todo.push_str(&format!("pick {renamed}\n"));
                }
                continue;
            }
            todo.push_str(&format!("pick {}\n", g.head.id));
            let last = g.parts.len() - 1;
            for (k, p) in g.parts.iter().enumerate() {
                if k < last {
                    todo.push_str(&format!("fixup {}\n", p.id));
                } else {
                    // Last part: takes the message of the whole group along, without an editor.
                    let parent = self.parents_of(&p.id)?[0].clone();
                    let tree = self.tree_of(&p.id)?;
                    let carrier = self.make_commit(&tree, &parent, &metas[&p.id], &message)?;
                    todo.push_str(&format!("fixup -C {carrier}\n"));
                }
            }
        }
        let path = self.git_dir()?.join("tak-cleanup-todo");
        std::fs::write(&path, todo).map_err(GitError::Spawn)?;
        // git starts the "editor" in its own sh; cp puts our todo list in place.
        let shown = path
            .to_string_lossy()
            .replace('\\', "/")
            .replace('\'', "'\\''");
        let editor = format!("sequence.editor=cp '{shown}'");
        let outcome = self.keeping_local(|| {
            self.with_conflicts(&[
                "-c",
                &editor,
                "-c",
                "core.editor=true",
                "rebase",
                "-i",
                "--no-autosquash",
                "--empty=keep",
                base,
            ])
        });
        let _ = std::fs::remove_file(&path);
        match outcome? {
            Outcome::Done => {
                let new_tip = self.run(&["rev-parse", "HEAD"])?.trim().to_string();
                Ok(CleanupResult::Done {
                    old_tip: tip.to_string(),
                    new_tip,
                })
            }
            Outcome::Conflicts(files) => Ok(CleanupResult::Conflicts(files)),
        }
    }

    /// Where "clean up commits" starts by default: the oldest commit that is not pushed yet,
    /// otherwise the oldest since main or master. `None` if there is nothing to clean up.
    pub fn cleanup_default_from(&self) -> Result<Option<String>> {
        let status = self.status()?;
        let branch = self.current_branch()?;
        let mut refs: Vec<String> = Vec::new();
        if let Some(up) = status.upstream {
            refs.push(up);
        }
        for r in [
            "origin/HEAD",
            "main",
            "master",
            "origin/main",
            "origin/master",
        ] {
            if r != branch {
                refs.push(r.to_string());
            }
        }
        for r in refs {
            if self
                .run(&[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    &format!("{r}^{{commit}}"),
                ])
                .is_err()
            {
                continue;
            }
            let list = self.run(&[
                "rev-list",
                "--reverse",
                "--first-parent",
                "HEAD",
                &format!("^{r}"),
            ])?;
            if let Some(first) = list.lines().next() {
                // The very first commit cannot be included; use the commit after it.
                if self.parents_of(first)?.is_empty() {
                    return Ok(list.lines().nth(1).map(String::from));
                }
                return Ok(Some(first.to_string()));
            }
        }
        Ok(None)
    }

    /// Resets the branch to the state from before the cleanup.
    pub fn cleanup_undo(&self, old_tip: &str, new_tip: &str) -> Result<()> {
        check_rev(old_tip)?;
        check_rev(new_tip)?;
        self.no_operation()?;
        let head = self.run(&["rev-parse", "HEAD"])?.trim().to_string();
        if head != new_tip {
            return Err(refused(Refusal::PlanStale));
        }
        self.keeping_local(|| self.run(&["reset", "--keep", old_tip]))?;
        Ok(())
    }

    /// Commits the staged changes as "fixup! …" for `target`.
    pub fn commit_fixup(&self, target: &str) -> Result<String> {
        check_rev(target)?;
        let status = self.status()?;
        if !status.changes.iter().any(|c| c.staged.is_some()) {
            return Err(refused(Refusal::NothingStaged));
        }
        self.run(&["commit", &format!("--fixup={target}")])?;
        Ok(self
            .run(&["rev-parse", "--short", "HEAD"])?
            .trim()
            .to_string())
    }
}
