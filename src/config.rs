//! Conservative, read-only configuration discovery.
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

pub fn inspect(entry: &Path) -> std::io::Result<Vec<String>> {
    let mut report = Vec::new();
    visit(entry, &mut HashSet::new(), &mut report)?;
    Ok(report)
}
fn visit(
    path: &Path,
    seen: &mut HashSet<PathBuf>,
    report: &mut Vec<String>,
) -> std::io::Result<()> {
    let path = fs::canonicalize(path)?;
    if !seen.insert(path.clone()) {
        report.push(format!("Repeated reference: {}", path.display()));
        return Ok(());
    }
    let source = fs::read_to_string(&path)?;
    let parent = path.parent().unwrap_or(Path::new("."));
    report.push(format!("File: {}", path.display()));
    let mut variables = HashMap::<String, PathBuf>::new();
    for (i, raw) in source.lines().enumerate() {
        let line = raw.trim();
        if line.starts_with("--") || line.starts_with('#') {
            continue;
        }
        if line.starts_with("hl.monitor(")
            || line
                .split_once('=')
                .is_some_and(|(k, _)| k.trim() == "monitor")
        {
            report.push(format!("Monitor rule: {}:{}", path.display(), i + 1));
        }
        // Recognize a narrow, non-executing subset of common Lua path assignments.
        if let Some((name, expression)) = line
            .strip_prefix("local ")
            .or_else(|| line.strip_prefix("do local "))
            .and_then(|s| s.split_once('='))
        {
            let name = name.trim();
            variables.remove(name);
            if let Some(value) = config_path(expression) {
                variables.insert(name.to_owned(), value);
            }
        }
        let target = if let Some(rest) = line.strip_prefix("require(") {
            literal(rest).map(|s| parent.join(s.replace('.', "/") + ".lua"))
        } else if let Some(rest) = line.strip_prefix("dofile(") {
            literal(rest).map(|s| parent.join(s)).or_else(|| {
                rest.split_once(')')
                    .and_then(|(name, _)| variables.get(name.trim()).cloned())
            })
        } else if let Some(rest) = line.split_once("dofile(").map(|(_, r)| r) {
            rest.split_once(')')
                .and_then(|(name, _)| variables.get(name.trim()).cloned())
        } else if let Some((key, value)) = line.split_once('=') {
            if key.trim() == "source" {
                let value = value.trim();
                if let Some(rest) = value.strip_prefix("~/") {
                    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(rest))
                } else {
                    Some(parent.join(value))
                }
            } else {
                None
            }
        } else {
            None
        };
        if let Some(target) = target {
            if let Err(e) = visit(&target, seen, report) {
                report.push(format!("Unresolved {}: {}", target.display(), e));
            }
        } else if line.contains("dofile(")
            || line.contains("require(")
            || line.starts_with("source")
        {
            report.push(format!(
                "Manual inspection required: {}:{}",
                path.display(),
                i + 1
            ));
        }
    }
    Ok(())
}
// Only accept the exact environment fallback idiom; arbitrary Lua is never evaluated.
fn config_path(expression: &str) -> Option<PathBuf> {
    let expression = expression.trim();
    let prefix = r#"(os.getenv("XDG_CONFIG_HOME") or os.getenv("HOME") .. "/.config")"#;
    let suffix = expression
        .strip_prefix(prefix)?
        .trim_start()
        .strip_prefix("..")?
        .trim_start();
    let suffix = suffix.strip_prefix('"')?;
    let (suffix, tail) = suffix.split_once('"')?;
    if !tail.trim().is_empty() && !tail.trim_start().starts_with(';') {
        return None;
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(PathBuf::from(format!("{}{}", base.to_str()?, suffix)))
}
fn literal(s: &str) -> Option<&str> {
    let s = s.trim_start();
    let quote = s.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let rest = &s[1..];
    let end = rest.find(quote)?;
    if !rest[end + 1..].trim_start().starts_with(')') {
        return None;
    }
    Some(&rest[..end])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn literal_imports() {
        assert_eq!(literal("\"monitors\")"), Some("monitors"));
        assert_eq!(literal("path)"), None);
        assert_eq!(literal("\"a\" .. suffix)"), None);
    }
}
