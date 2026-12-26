//! Read-only runtime configuration discovery.
use serde::Deserialize;
use std::{collections::BTreeSet, fs, path::PathBuf, process::Command};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(Deserialize)]
struct Instance {
    instance: String,
    pid: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    config_provider: String,
}
pub(crate) struct Discovery {
    pub root: PathBuf,
    pub provider: String,
    pub pid: u32,
    pub modules: BTreeSet<PathBuf>,
    pub warnings: Vec<String>,
}
fn ctl(args: &[&str]) -> Result<String> {
    let out = Command::new("hyprctl").args(args).output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    Ok(String::from_utf8(out.stdout)?)
}
pub(crate) fn discover() -> Result<Discovery> {
    let instances: Vec<Instance> = serde_json::from_str(&ctl(&["instances", "-j"])?)?;
    let signature = std::env::var("HYPRLAND_INSTANCE_SIGNATURE")?;
    let instance = instances
        .into_iter()
        .find(|i| i.instance == signature)
        .ok_or("Current Hyprland instance not found")?;
    let status: Status = serde_json::from_str(&ctl(&["-j", "status"])?)?;
    let proc = PathBuf::from(format!("/proc/{}", instance.pid));
    let args = fs::read(proc.join("cmdline"))?;
    let args: Vec<_> = args
        .split(|b| *b == 0)
        .filter(|b| !b.is_empty())
        .map(std::str::from_utf8)
        .collect::<std::result::Result<_, _>>()?;
    let env = fs::read(proc.join("environ"))?;
    let get = |key: &str| -> Option<PathBuf> {
        env.split(|b| *b == 0)
            .filter_map(|b| std::str::from_utf8(b).ok())
            .find_map(|s| s.strip_prefix(key).map(PathBuf::from))
            .filter(|p| p.is_absolute())
    };
    let filename = match status.config_provider.as_str() {
        "lua" => "hyprland.lua",
        "hyprlang" | "legacy" | "conf" => "hyprland.conf",
        _ => return Err(format!("Unknown config provider: {}", status.config_provider).into()),
    };
    let mut explicit = None;
    for (i, arg) in args.iter().enumerate().skip(1) {
        if *arg == "--config" || *arg == "-c" {
            explicit = Some(PathBuf::from(
                *args.get(i + 1).ok_or("Missing config argument")?,
            ));
        } else if let Some(p) = arg.strip_prefix("--config=") {
            explicit = Some(PathBuf::from(p));
        }
    }
    let root = if let Some(p) = explicit {
        if p.is_absolute() {
            p
        } else {
            fs::read_link(proc.join("cwd"))?.join(p)
        }
    } else {
        get("XDG_CONFIG_HOME=")
            .or_else(|| get("HOME=").map(|p| p.join(".config")))
            .ok_or("No compositor config directory")?
            .join("hypr")
            .join(filename)
    };
    let root = root.canonicalize()?;
    let mut warnings = Vec::new();
    let mut modules = BTreeSet::new();
    if status.config_provider == "lua" {
        let expr = r#"(function() local t = {}; for k in pairs(package.loaded) do local p = package.searchpath(k, package.path); if p then t[#t+1] = k .. " -> " .. p end end; table.sort(t); return table.concat(t, "\n") end)()"#;
        match ctl(&["repl", expr]) {
            Ok(output) => {
                for line in output.lines() {
                    if let Some((_, p)) = line.split_once(" -> ") {
                        let p = PathBuf::from(p);
                        let p = if p.is_absolute() {
                            p
                        } else {
                            fs::read_link(proc.join("cwd"))?.join(p)
                        };
                        match p.canonicalize() {
                            Ok(p) => {
                                modules.insert(p);
                            }
                            Err(e) => warnings.push(format!("Module path unresolved: {e}")),
                        }
                    } else if !line.trim().is_empty() {
                        warnings.push(format!("Unexpected Lua response: {line}"));
                    }
                }
            }
            Err(e) => warnings.push(format!("Module discovery failed: {e}")),
        }
    }
    Ok(Discovery {
        root,
        provider: status.config_provider,
        pid: instance.pid,
        modules,
        warnings,
    })
}
impl Discovery {
    pub(crate) fn report(&self) -> Result<Vec<String>> {
        let mut lines = crate::config::inspect(&self.root)?;
        let scanned: BTreeSet<_> = lines
            .iter()
            .filter_map(|l| l.strip_prefix("File: ").map(PathBuf::from))
            .collect();
        for p in self.modules.difference(&scanned) {
            match crate::config::inspect(p) {
                Ok(extra) => {
                    for l in extra {
                        if !lines.contains(&l) {
                            lines.push(l);
                        }
                    }
                }
                Err(e) => lines.push(format!("Unresolved {}: {e}", p.display())),
            }
        }
        Ok(lines)
    }
}
