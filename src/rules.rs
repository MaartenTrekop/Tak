//! Regels: branches automatisch bijwerken, met een voorcheck die niets wijzigt.
//!
//! Uitgangspunten:
//! - een regel doet nooit iets waarvoor een force-push nodig is;
//! - bij een conflict of een uiteengelopen branch stopt de regel voor die branch
//!   en verandert er niets;
//! - een branch die niet is uitgecheckt, wordt bijgewerkt zonder de werkmap aan te raken.
//!
//! Regels horen bij een repository en staan in `.git/tak-rules`, in git-config-formaat.
//! Ze komen dus nooit in een commit terecht.

use std::fmt;
use std::path::PathBuf;

use crate::git::{absent_on, run_plain, Branch, BranchKind, GitError, Repo, Tracking};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Zet branches vooruit naar hun upstream.
    FastForward,
    /// Merget de basisbranch in de branches. Daar is geen force-push voor nodig.
    MergeBase,
    /// Verwijdert lokale branches waarvan de upstream weg is en die in de basis zitten.
    DeleteMerged,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Action::FastForward => "fast-forward",
            Action::MergeBase => "merge-base",
            Action::DeleteMerged => "delete-merged",
        }
    }

    pub fn parse(text: &str) -> Option<Action> {
        match text {
            "fast-forward" => Some(Action::FastForward),
            "merge-base" => Some(Action::MergeBase),
            "delete-merged" => Some(Action::DeleteMerged),
            _ => None,
        }
    }

    fn needs_base(self) -> bool {
        self != Action::FastForward
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// Alleen als de gebruiker de regel zelf start.
    Manual,
    /// Elke keer nadat er is opgehaald.
    AfterFetch,
}

impl Trigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Trigger::Manual => "manual",
            Trigger::AfterFetch => "after-fetch",
        }
    }

    pub fn parse(text: &str) -> Option<Trigger> {
        match text {
            "manual" => Some(Trigger::Manual),
            "after-fetch" => Some(Trigger::AfterFetch),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// Korte naam: kleine letters, cijfers en streepjes.
    pub id: String,
    pub name: String,
    pub action: Action,
    /// Op welke lokale branches de regel werkt; `*` staat voor elk stuk tekst, bijvoorbeeld `feature/*`.
    pub pattern: String,
    /// De basisbranch voor mergen en opruimen, bijvoorbeeld `main` of `origin/main`.
    pub base: Option<String>,
    pub trigger: Trigger,
    pub enabled: bool,
}

#[derive(Debug)]
pub enum RuleError {
    Git(GitError),
    Io(std::io::Error),
    /// Een veld van de regel is ongeldig; de tekst is de vaste code.
    Invalid(&'static str),
    Unknown(String),
}

impl RuleError {
    pub fn code(&self) -> &'static str {
        match self {
            RuleError::Git(e) => e.code(),
            RuleError::Io(_) => "rule_file",
            RuleError::Invalid(code) => code,
            RuleError::Unknown(_) => "rule_unknown",
        }
    }

    pub fn arg(&self) -> Option<String> {
        match self {
            RuleError::Git(e) => e.arg(),
            RuleError::Unknown(id) => Some(id.clone()),
            _ => None,
        }
    }
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuleError::Git(e) => write!(f, "{e}"),
            RuleError::Io(e) => write!(f, "cannot reach the rules file: {e}"),
            RuleError::Invalid(code) => write!(
                f,
                "invalid rule: {}",
                match *code {
                    "rule_id" =>
                        "the short name may only contain lowercase letters, digits and dashes",
                    "rule_name" => "the name is empty or contains characters that are not allowed",
                    "rule_pattern" =>
                        "the branch pattern is empty or contains characters that are not allowed",
                    "rule_base" => "this action needs a base branch",
                    _ => "a field is invalid",
                }
            ),
            RuleError::Unknown(id) => write!(f, "unknown rule: {id}"),
        }
    }
}

impl std::error::Error for RuleError {}

impl From<GitError> for RuleError {
    fn from(e: GitError) -> Self {
        RuleError::Git(e)
    }
}

impl From<std::io::Error> for RuleError {
    fn from(e: std::io::Error) -> Self {
        RuleError::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, RuleError>;

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && !id.starts_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Tekens die in een branchnaam of patroon mogen. Een streepje vooraan mag niet,
/// zodat de waarde nooit als optie van git gelezen wordt.
fn valid_ref(text: &str, allow_star: bool) -> bool {
    !text.is_empty()
        && !text.starts_with('-')
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._/-".contains(c) || (allow_star && c == '*'))
}

impl Rule {
    pub fn validate(&self) -> Result<()> {
        if !valid_id(&self.id) {
            return Err(RuleError::Invalid("rule_id"));
        }
        if self.name.trim().is_empty()
            || self.name.starts_with('-')
            || self.name.contains(['\n', '\r', '\0'])
        {
            return Err(RuleError::Invalid("rule_name"));
        }
        if !valid_ref(&self.pattern, true) {
            return Err(RuleError::Invalid("rule_pattern"));
        }
        match &self.base {
            Some(base) if valid_ref(base, false) => Ok(()),
            None if !self.action.needs_base() => Ok(()),
            _ => Err(RuleError::Invalid("rule_base")),
        }
    }
}

/// Past `*` in het patroon op elk stuk tekst, ook met schuine strepen erin.
pub fn matches(pattern: &str, name: &str) -> bool {
    fn go(p: &[u8], n: &[u8]) -> bool {
        match p.split_first() {
            None => n.is_empty(),
            Some((b'*', rest)) => (0..=n.len()).any(|i| go(rest, &n[i..])),
            Some((c, rest)) => n
                .split_first()
                .is_some_and(|(d, tail)| c == d && go(rest, tail)),
        }
    }
    go(pattern.as_bytes(), name.as_bytes())
}

/// De opgeslagen regels van één repository.
#[derive(Debug, Clone)]
pub struct RuleStore {
    file: PathBuf,
}

impl RuleStore {
    pub fn at(file: impl Into<PathBuf>) -> RuleStore {
        RuleStore { file: file.into() }
    }

    /// Het regelbestand in de `.git`-map van deze repository.
    pub fn for_repo(repo: &Repo) -> Result<RuleStore> {
        let dir = repo.run(&["rev-parse", "--git-common-dir"])?;
        let dir = PathBuf::from(dir.trim_end_matches(['\n', '\r']));
        let dir = if dir.is_absolute() {
            dir
        } else {
            repo.root().join(dir)
        };
        Ok(RuleStore::at(dir.join("tak-rules")))
    }

    fn file_arg(&self) -> Result<&str> {
        self.file
            .to_str()
            .ok_or(RuleError::Invalid("rule_file_path"))
    }

    pub fn list(&self) -> Result<Vec<Rule>> {
        if !self.file.exists() {
            return Ok(Vec::new());
        }
        let out = run_plain(&["config", "--file", self.file_arg()?, "--null", "--list"])?;
        let mut rules: Vec<Rule> = Vec::new();
        for record in out.split('\0').filter(|r| !r.is_empty()) {
            let (key, value) = record.split_once('\n').unwrap_or((record, ""));
            let Some(rest) = key.strip_prefix("rule.") else {
                continue;
            };
            let Some((id, var)) = rest.rsplit_once('.') else {
                continue;
            };
            let index = match rules.iter().position(|r| r.id == id) {
                Some(i) => i,
                None => {
                    rules.push(Rule {
                        id: id.to_string(),
                        name: String::new(),
                        action: Action::FastForward,
                        pattern: String::new(),
                        base: None,
                        trigger: Trigger::Manual,
                        enabled: true,
                    });
                    rules.len() - 1
                }
            };
            let rule = &mut rules[index];
            match var {
                "name" => rule.name = value.to_string(),
                "action" => rule.action = Action::parse(value).unwrap_or(Action::FastForward),
                "pattern" => rule.pattern = value.to_string(),
                "base" => rule.base = Some(value.to_string()),
                "trigger" => rule.trigger = Trigger::parse(value).unwrap_or(Trigger::Manual),
                "enabled" => rule.enabled = value != "false",
                _ => {}
            }
        }
        Ok(rules)
    }

    pub fn get(&self, id: &str) -> Result<Rule> {
        self.list()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| RuleError::Unknown(id.to_string()))
    }

    /// Voegt een regel toe of overschrijft de regel met dezelfde korte naam.
    pub fn save(&self, rule: &Rule) -> Result<()> {
        rule.validate()?;
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = self.file_arg()?;
        let key = |var: &str| format!("rule.{}.{var}", rule.id);
        let set = |var: &str, value: &str| {
            run_plain(&["config", "--file", file, &key(var), value]).map(drop)
        };
        set("name", &rule.name)?;
        set("action", rule.action.as_str())?;
        set("pattern", &rule.pattern)?;
        match &rule.base {
            Some(base) => set("base", base)?,
            None => absent_on(
                5,
                run_plain(&["config", "--file", file, "--unset", &key("base")]),
            )
            .map(drop)?,
        }
        set("trigger", rule.trigger.as_str())?;
        set("enabled", if rule.enabled { "true" } else { "false" })?;
        Ok(())
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        self.get(id)?;
        let section = format!("rule.{id}");
        run_plain(&[
            "config",
            "--file",
            self.file_arg()?,
            "--remove-section",
            &section,
        ])?;
        Ok(())
    }
}

/// Wat een regel voor één branch heeft gedaan of zou doen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub branch: String,
    /// Vaste code van de uitkomst, bijvoorbeeld `would_fast_forward` of `conflict`.
    pub code: &'static str,
    /// Aantal commits waar het om gaat.
    pub count: u32,
    /// De botsende bestanden bij een conflict.
    pub files: Vec<String>,
    /// Er is echt iets gewijzigd.
    pub changed: bool,
    /// De regel is voor deze branch gestopt en de gebruiker moet zelf iets doen.
    pub blocked: bool,
}

fn step(branch: &str, code: &'static str) -> Step {
    Step {
        branch: branch.to_string(),
        code,
        count: 0,
        files: Vec::new(),
        changed: false,
        blocked: false,
    }
}

fn count(repo: &Repo, range: &str) -> Result<u32> {
    let out = repo.run(&["rev-list", "--count", range, "--"])?;
    out.trim()
        .parse()
        .map_err(|_| RuleError::Git(GitError::Parse(format!("unreadable count: {out:?}"))))
}

fn tip(repo: &Repo, name: &str) -> Result<String> {
    let spec = format!("{name}^{{commit}}");
    Ok(repo
        .run(&["rev-parse", "--verify", "--quiet", &spec])?
        .trim()
        .to_string())
}

/// Zet een niet-uitgecheckte branch op een nieuwe commit, alleen als hij nog staat waar we dachten.
fn move_branch(repo: &Repo, branch: &Branch, new: &str, reason: &str) -> Result<()> {
    let reference = format!("refs/heads/{}", branch.name);
    repo.run(&["update-ref", "-m", reason, &reference, new, &branch.tip])?;
    Ok(())
}

/// De werkmap heeft wijzigingen in bestanden die git kent.
fn has_tracked_changes(repo: &Repo) -> Result<bool> {
    Ok(repo.status()?.changes.iter().any(|c| {
        c.conflicted
            || c.staged.is_some()
            || c.unstaged
                .is_some_and(|k| k != crate::git::ChangeKind::Untracked)
    }))
}

fn fast_forward(
    repo: &Repo,
    branch: &Branch,
    target: &str,
    behind: u32,
    apply: bool,
) -> Result<Step> {
    if !apply {
        return Ok(Step {
            count: behind,
            ..step(&branch.name, "would_fast_forward")
        });
    }
    if branch.is_head {
        // git weigert dit zelf als een lokale wijziging in de weg zit; dan verandert er niets.
        if repo
            .run(&["merge", "--ff-only", "--quiet", target])
            .is_err()
        {
            return Ok(Step {
                blocked: true,
                ..step(&branch.name, "dirty_worktree")
            });
        }
    } else {
        move_branch(repo, branch, &tip(repo, target)?, "tak: fast-forward")?;
    }
    Ok(Step {
        count: behind,
        changed: true,
        ..step(&branch.name, "fast_forwarded")
    })
}

fn run_fast_forward(repo: &Repo, branches: &[&Branch], apply: bool) -> Result<Vec<Step>> {
    let mut steps = Vec::new();
    for branch in branches {
        let s = match (&branch.upstream, &branch.tracking) {
            (_, Tracking::None) | (None, _) => step(&branch.name, "no_upstream"),
            (_, Tracking::Gone) => step(&branch.name, "upstream_gone"),
            (_, Tracking::Counts { behind: 0, .. }) => step(&branch.name, "up_to_date"),
            (_, Tracking::Counts { ahead, behind }) if *ahead > 0 => Step {
                count: *behind,
                blocked: true,
                ..step(&branch.name, "diverged")
            },
            (Some(upstream), Tracking::Counts { behind, .. }) => {
                fast_forward(repo, branch, upstream, *behind, apply)?
            }
        };
        steps.push(s);
    }
    Ok(steps)
}

fn run_merge_base(repo: &Repo, branches: &[&Branch], base: &str, apply: bool) -> Result<Vec<Step>> {
    let base_tip = tip(repo, base)?;
    let mut steps = Vec::new();
    for branch in branches.iter().filter(|b| b.name != base) {
        let name = branch.name.as_str();
        let behind = count(repo, &format!("{name}..{base}"))?;
        if behind == 0 {
            steps.push(step(name, "up_to_date"));
            continue;
        }
        // De branch heeft niets eigens: vooruitzetten is genoeg, een merge-commit is niet nodig.
        if count(repo, &format!("{base}..{name}"))? == 0 {
            steps.push(fast_forward(repo, branch, base, behind, apply)?);
            continue;
        }
        // Proefmerge in het geheugen: raakt de branch en de werkmap niet aan.
        let (code, out) = repo.run_status(&[
            "merge-tree",
            "--write-tree",
            "--name-only",
            "--no-messages",
            name,
            base,
        ])?;
        let mut lines = out.lines();
        let tree = lines.next().unwrap_or("").to_string();
        if code == 1 {
            let files = lines
                .take_while(|l| !l.is_empty())
                .map(String::from)
                .collect();
            steps.push(Step {
                count: behind,
                files,
                blocked: true,
                ..step(name, "conflict")
            });
            continue;
        }
        if code != 0 || tree.is_empty() {
            return Err(RuleError::Git(GitError::Parse(format!(
                "merge-tree gave code {code}: {out:?}"
            ))));
        }
        if !apply {
            steps.push(Step {
                count: behind,
                ..step(name, "would_merge")
            });
            continue;
        }
        let message = format!("Merge {base} into {name}");
        if branch.is_head {
            if has_tracked_changes(repo)? {
                steps.push(Step {
                    blocked: true,
                    ..step(name, "dirty_worktree")
                });
                continue;
            }
            if let Err(e) = repo.run(&["merge", "--no-edit", "--quiet", "-m", &message, base]) {
                let _ = repo.run(&["merge", "--abort"]);
                return Err(e.into());
            }
        } else {
            let commit = repo.run(&[
                "commit-tree",
                &tree,
                "-p",
                &branch.tip,
                "-p",
                &base_tip,
                "-m",
                &message,
            ])?;
            move_branch(repo, branch, commit.trim(), "tak: merge base")?;
        }
        steps.push(Step {
            count: behind,
            changed: true,
            ..step(name, "merged")
        });
    }
    Ok(steps)
}

fn run_delete_merged(
    repo: &Repo,
    branches: &[&Branch],
    base: &str,
    apply: bool,
) -> Result<Vec<Step>> {
    let mut steps = Vec::new();
    for branch in branches
        .iter()
        .filter(|b| b.name != base && b.tracking == Tracking::Gone)
    {
        let name = branch.name.as_str();
        if branch.is_head {
            steps.push(step(name, "is_current"));
            continue;
        }
        let (code, _) = repo.run_status(&["merge-base", "--is-ancestor", name, base])?;
        if code != 0 {
            steps.push(step(name, "not_merged"));
        } else if !apply {
            steps.push(step(name, "would_delete"));
        } else {
            repo.run(&["branch", "-D", "--quiet", name])?;
            steps.push(Step {
                changed: true,
                ..step(name, "deleted")
            });
        }
    }
    Ok(steps)
}

/// Voert een regel uit. Met `apply = false` is het een droogloop: de uitkomst zegt wat er
/// zou gebeuren en er verandert niets.
pub fn evaluate(repo: &Repo, rule: &Rule, apply: bool) -> Result<Vec<Step>> {
    rule.validate()?;
    let all = repo.branches()?;
    let branches: Vec<&Branch> = all
        .iter()
        .filter(|b| b.kind == BranchKind::Local && matches(&rule.pattern, &b.name))
        .collect();
    let base = rule.base.as_deref().unwrap_or("");
    if rule.action.needs_base() && !all.iter().any(|b| b.name == base) {
        return Ok(vec![Step {
            blocked: true,
            ..step(base, "base_missing")
        }]);
    }
    match rule.action {
        Action::FastForward => run_fast_forward(repo, &branches, apply),
        Action::MergeBase => run_merge_base(repo, &branches, base, apply),
        Action::DeleteMerged => run_delete_merged(repo, &branches, base, apply),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patroon_met_sterretje() {
        assert!(matches("main", "main"));
        assert!(!matches("main", "main2"));
        assert!(matches("feature/*", "feature/a/b"));
        assert!(!matches("feature/*", "fix/a"));
        assert!(matches("*", "wat/dan/ook"));
        assert!(matches("*-wip", "x-wip"));
        assert!(matches("a*c*e", "abcde"));
        assert!(!matches("a*c*e", "abcd"));
    }

    fn rule() -> Rule {
        Rule {
            id: "bijwerken".into(),
            name: "Feature-branches bijwerken".into(),
            action: Action::MergeBase,
            pattern: "feature/*".into(),
            base: Some("main".into()),
            trigger: Trigger::AfterFetch,
            enabled: true,
        }
    }

    #[test]
    fn keurt_ongeldige_regels_af() {
        assert!(rule().validate().is_ok());
        let check = |edit: fn(&mut Rule), code: &str| {
            let mut r = rule();
            edit(&mut r);
            assert_eq!(r.validate().unwrap_err().code(), code);
        };
        check(|r| r.id = "Met Spatie".into(), "rule_id");
        check(|r| r.name = " ".into(), "rule_name");
        check(|r| r.pattern = "--force".into(), "rule_pattern");
        check(|r| r.pattern = "feature/* ; rm".into(), "rule_pattern");
        check(|r| r.base = None, "rule_base");
        check(|r| r.base = Some("ma*in".into()), "rule_base");
        // Vooruitzetten heeft geen basis nodig.
        let mut r = rule();
        r.action = Action::FastForward;
        r.base = None;
        assert!(r.validate().is_ok());
    }
}
