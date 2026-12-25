//! Conservative, read-only configuration discovery.
use std::{collections::HashSet, fs, path::{Path, PathBuf}};

pub fn inspect(entry: &Path) -> std::io::Result<Vec<String>> {
    let mut report = Vec::new();
    visit(entry, &mut HashSet::new(), &mut report)?;
    Ok(report)
}
fn visit(path: &Path, seen: &mut HashSet<PathBuf>, report: &mut Vec<String>) -> std::io::Result<()> {
    let path = fs::canonicalize(path)?;
    if !seen.insert(path.clone()) {
        report.push(format!("Repeated reference: {}", path.display()));
        return Ok(());
    }
    let source = fs::read_to_string(&path)?;
    let parent = path.parent().unwrap_or(Path::new("."));
    report.push(format!("File: {}", path.display()));
    for (i, raw) in source.lines().enumerate() {
        let line = raw.trim();
        if line.starts_with("--") || line.starts_with('#') { continue; }
        if line.starts_with("hl.monitor(") || line.split_once('=').is_some_and(|(k,_)| k.trim()=="monitor") {
            report.push(format!("Monitor rule: {}:{}", path.display(), i+1));
        }
        let target = if let Some(rest) = line.strip_prefix("require(") {
            literal(rest).map(|s| parent.join(s.replace('.', "/") + ".lua"))
        } else if let Some(rest) = line.strip_prefix("dofile(") {
            literal(rest).map(|s| parent.join(s))
        } else if let Some((key,value)) = line.split_once('=') {
            if key.trim()=="source" {
                let value=value.trim();
                if let Some(rest)=value.strip_prefix("~/") {
                    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(rest))
                } else { Some(parent.join(value)) }
            } else { None }
        } else { None };
        if let Some(target) = target {
            if let Err(e)=visit(&target,seen,report) {
                report.push(format!("Unresolved {}: {}",target.display(),e));
            }
        } else if line.contains("dofile(") || line.contains("require(") || line.starts_with("source") {
            report.push(format!("Manual inspection required: {}:{}",path.display(),i+1));
        }
    }
    Ok(())
}
fn literal(s: &str) -> Option<&str> {
    let s=s.trim_start();
    let quote=s.chars().next()?;
    if quote != '"' && quote != '\'' { return None; }
    let rest=&s[1..];
    let end=rest.find(quote)?;
    if !rest[end+1..].trim_start().starts_with(')') { return None; }
    Some(&rest[..end])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn literal_imports() {
        assert_eq!(literal("\"monitors\")"),Some("monitors"));
        assert_eq!(literal("path)"),None);
        assert_eq!(literal("\"a\" .. suffix)"),None);
    }
}
