//! Antwoorden van GitHub omzetten: runs, jobs, logs en workflow-invoer.

use serde_json::Value;

use super::*;

pub(super) fn list<'a>(value: &'a Value, key: &str) -> Result<&'a Vec<Value>> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| ApiError::Parse(format!("no {key}")))
}

pub(super) fn str_field(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

pub(super) fn num(value: &Value, key: &str) -> Result<u64> {
    value
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| ApiError::Parse(format!("no {key}")))
}

pub(super) fn parse_run(r: &Value) -> Result<Run> {
    let sha = str_field(r, "head_sha").unwrap_or_default();
    Ok(Run {
        id: num(r, "id")?,
        workflow: str_field(r, "name").unwrap_or_default(),
        workflow_id: r.get("workflow_id").and_then(Value::as_u64).unwrap_or(0),
        title: str_field(r, "display_title").unwrap_or_default(),
        number: r.get("run_number").and_then(Value::as_u64).unwrap_or(0),
        event: str_field(r, "event").unwrap_or_default(),
        status: str_field(r, "status").unwrap_or_default(),
        conclusion: str_field(r, "conclusion"),
        branch: str_field(r, "head_branch").unwrap_or_default(),
        sha: sha.chars().take(7).collect(),
        actor: r
            .get("actor")
            .and_then(|a| str_field(a, "login"))
            .unwrap_or_default(),
        created_at: str_field(r, "created_at").unwrap_or_default(),
        started_at: str_field(r, "run_started_at")
            .or_else(|| str_field(r, "created_at"))
            .unwrap_or_default(),
        updated_at: str_field(r, "updated_at").unwrap_or_default(),
        url: str_field(r, "html_url").unwrap_or_default(),
    })
}

pub(super) fn parse_job(j: &Value) -> Result<Job> {
    let steps = j
        .get("steps")
        .and_then(Value::as_array)
        .map(|steps| {
            steps
                .iter()
                .map(|s| Step {
                    number: s.get("number").and_then(Value::as_u64).unwrap_or(0),
                    name: str_field(s, "name").unwrap_or_default(),
                    status: str_field(s, "status").unwrap_or_default(),
                    conclusion: str_field(s, "conclusion"),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Job {
        id: num(j, "id")?,
        name: str_field(j, "name").unwrap_or_default(),
        status: str_field(j, "status").unwrap_or_default(),
        conclusion: str_field(j, "conclusion"),
        started_at: str_field(j, "started_at"),
        completed_at: str_field(j, "completed_at"),
        url: str_field(j, "html_url").unwrap_or_default(),
        steps,
    })
}

/// Maakt een log leesbaar: tijdstempels en kleurcodes eruit, groepen en fouten herkend,
/// en alleen de laatste regels.
pub fn parse_log(text: &str) -> Log {
    let all: Vec<&str> = text.lines().collect();
    let skip = all.len().saturating_sub(LOG_LINES);
    let mut lines = Vec::new();
    for raw in &all[skip..] {
        let line = strip_ansi(strip_timestamp(raw.trim_end_matches('\r')));
        let (kind, text) = if let Some(rest) = line.strip_prefix("##[group]") {
            (LogKind::Group, rest.to_string())
        } else if line.starts_with("##[endgroup]") {
            continue;
        } else if let Some(rest) = line.strip_prefix("##[error]") {
            (LogKind::Error, rest.to_string())
        } else if let Some(rest) = line.strip_prefix("##[warning]") {
            (LogKind::Warning, rest.to_string())
        } else if let Some(rest) = line.strip_prefix("[command]") {
            (LogKind::Command, rest.to_string())
        } else {
            (LogKind::Normal, line)
        };
        lines.push(LogLine { kind, text });
    }
    Log {
        lines,
        truncated: skip > 0,
    }
}

/// `2026-11-17T10:00:00.1234567Z tekst` wordt `tekst`.
pub(super) fn strip_timestamp(line: &str) -> &str {
    match line.split_once(' ') {
        Some((stamp, rest))
            if stamp.len() >= 20
                && stamp.ends_with('Z')
                && stamp.as_bytes().get(4) == Some(&b'-')
                && stamp.as_bytes().get(10) == Some(&b'T') =>
        {
            rest
        }
        _ => line,
    }
}

/// Haalt kleur- en opmaakcodes (ESC [ … letter) uit een regel.
pub(super) fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Leest de invoervelden van `workflow_dispatch` uit een workflowbestand.
/// `Ok(None)` betekent dat de workflow niet met de hand te starten is.
pub fn dispatch_inputs(yaml: &str) -> std::result::Result<Option<Vec<Input>>, String> {
    use yaml_rust2::{Yaml, YamlLoader};
    let docs = YamlLoader::load_from_str(yaml).map_err(|e| e.to_string())?;
    let Some(doc) = docs.first() else {
        return Ok(None);
    };
    // YAML 1.1 leest `on` soms als `true`; beide vormen tellen.
    let on = match (&doc["on"], doc.as_hash()) {
        (Yaml::BadValue, Some(map)) => map.get(&Yaml::Boolean(true)).unwrap_or(&Yaml::BadValue),
        (other, _) => other,
    };
    let trigger = match on {
        Yaml::String(s) if s == "workflow_dispatch" => return Ok(Some(Vec::new())),
        Yaml::Array(items) => {
            let has = items
                .iter()
                .any(|i| i.as_str() == Some("workflow_dispatch"));
            return Ok(has.then(Vec::new));
        }
        Yaml::Hash(map) => match map.get(&Yaml::String("workflow_dispatch".into())) {
            Some(t) => t,
            None => return Ok(None),
        },
        _ => return Ok(None),
    };
    let mut inputs = Vec::new();
    if let Yaml::Hash(fields) = &trigger["inputs"] {
        for (name, spec) in fields {
            let Some(name) = name.as_str() else { continue };
            let text = |key: &str| match &spec[key] {
                Yaml::String(s) => Some(s.clone()),
                Yaml::Boolean(b) => Some(b.to_string()),
                Yaml::Integer(i) => Some(i.to_string()),
                Yaml::Real(r) => Some(r.clone()),
                _ => None,
            };
            let kind = match text("type").as_deref() {
                Some("boolean") => InputKind::Boolean,
                Some("number") => InputKind::Number,
                Some("environment") => InputKind::Environment,
                Some("choice") => InputKind::Choice(
                    spec["options"]
                        .as_vec()
                        .map(|o| {
                            o.iter()
                                .filter_map(|v| match v {
                                    Yaml::String(s) => Some(s.clone()),
                                    Yaml::Integer(i) => Some(i.to_string()),
                                    Yaml::Boolean(b) => Some(b.to_string()),
                                    _ => None,
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                ),
                _ => InputKind::String,
            };
            inputs.push(Input {
                name: name.to_string(),
                description: text("description").unwrap_or_default(),
                required: matches!(spec["required"], Yaml::Boolean(true)),
                default: text("default"),
                kind,
            });
        }
    }
    Ok(Some(inputs))
}

/// Codeert een stuk van een adres (pad of zoekwaarde).
pub(super) fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Base64 zoals GitHub het voor bestandsinhoud gebruikt (met regeleinden ertussen).
pub(super) fn decode_base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}
