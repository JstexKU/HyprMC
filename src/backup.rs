//! Flat backup store. No original configuration is modified.
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

pub(crate) fn directory() -> io::Result<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .ok_or_else(|| io::Error::other("No state directory"))?;
    Ok(base.join("hyprmc/backups"))
}

pub(crate) fn create(source: &Path) -> io::Result<PathBuf> {
    let source = source.canonicalize()?;
    if !source.is_file() {
        return Err(io::Error::other("Expected regular file"));
    }
    let data = fs::read(&source)?;
    let dir = directory()?;
    fs::create_dir_all(&dir)?;
    let date = std::process::Command::new("date")
        .arg("+%Y-%m-%d_%H-%M-%S")
        .output()?;
    if !date.status.success() {
        return Err(io::Error::other("Cannot obtain backup date"));
    }
    let stamp = String::from_utf8_lossy(&date.stdout);
    let name = source
        .file_name()
        .ok_or_else(|| io::Error::other("Missing filename"))?
        .to_string_lossy();
    for i in 0..1000 {
        let path = dir.join(format!("{name}.{}.{i:03}.bak", stamp.trim()));
        let mut file = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let meta = path.with_extension("bak.json");
        let result = (|| -> io::Result<()> {
            file.write_all(&data)?;
            file.sync_all()?;
            let mut m = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&meta)?;
            let json=serde_json::to_vec(&serde_json::json!({"source":source.to_str().ok_or_else(||io::Error::other("Non-UTF8 source path"))?})).map_err(io::Error::other)?;
            if let Err(e) = m.write_all(&json).and_then(|_| m.sync_all()) {
                let _ = fs::remove_file(&meta);
                return Err(e);
            }
            Ok(())
        })();
        if let Err(e) = result {
            let _ = fs::remove_file(&path);
            return Err(e);
        }
        return Ok(path);
    }
    Err(io::Error::other("Backup name collision"))
}

pub(crate) fn list() -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(directory()?) {
        Ok(v) => v,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    let mut files = Vec::new();
    for entry in entries {
        let e = entry?;
        if e.file_type()?.is_file() && e.path().extension().is_some_and(|x| x == "bak") {
            files.push(e.path());
        }
    }
    files.sort();
    Ok(files)
}

pub(crate) fn delete(name: &str) -> io::Result<()> {
    let p = Path::new(name);
    if p.file_name().and_then(|n| n.to_str()) != Some(name)
        || p.extension().is_none_or(|x| x != "bak")
    {
        return Err(io::Error::other("Expected backup filename only"));
    }
    let path = directory()?.join(p);
    if !fs::symlink_metadata(&path)?.file_type().is_file() {
        return Err(io::Error::other("Not a regular backup"));
    }
    fs::remove_file(&path)?;
    match fs::remove_file(path.with_extension("bak.json")) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

pub(crate) fn restore_source(name: &str) -> io::Result<(PathBuf, PathBuf)> {
    let p = Path::new(name);
    if p.file_name().and_then(|n| n.to_str()) != Some(name)
        || p.extension().is_none_or(|x| x != "bak")
    {
        return Err(io::Error::other("Expected backup filename only"));
    }
    let backup = directory()?.join(p);
    let meta = backup.with_extension("bak.json");
    for p in [&backup, &meta] {
        if !fs::symlink_metadata(p)?.is_file() {
            return Err(io::Error::other("Expected regular backup and metadata"));
        }
    }
    let v: serde_json::Value =
        serde_json::from_slice(&fs::read(meta)?).map_err(io::Error::other)?;
    let source = PathBuf::from(
        v.get("source")
            .and_then(|v| v.as_str())
            .ok_or_else(|| io::Error::other("Missing source path"))?,
    );
    if !source.is_absolute()
        || source.canonicalize()? != source
        || !fs::symlink_metadata(&source)?.is_file()
    {
        return Err(io::Error::other(
            "Original must be an existing regular file at its recorded path",
        ));
    }
    if source.starts_with(directory()?.canonicalize()?) {
        return Err(io::Error::other("Cannot restore into backup store"));
    }
    Ok((backup, source))
}
pub(crate) fn restore(name: &str) -> io::Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let (backup, source) = restore_source(name)?;
    let data = fs::read(backup)?;
    let original = fs::read(&source)?;
    let mode = fs::metadata(&source)?.permissions().mode() & 0o777;
    let safety = create(&source)?;
    if fs::read(&safety)? != original {
        return Err(io::Error::other(
            "Original changed during backup; restore cancelled",
        ));
    }
    let parent = source
        .parent()
        .ok_or_else(|| io::Error::other("Missing parent"))?;
    for i in 0..1000 {
        let temp = parent.join(format!(".hyprmc-restore-{}-{i}.tmp", std::process::id()));
        let mut file = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
        {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let result = (|| -> io::Result<()> {
            file.write_all(&data)?;
            file.set_permissions(fs::Permissions::from_mode(mode))?;
            file.sync_all()?;
            if source.canonicalize()? != source || fs::read(&source)? != original {
                return Err(io::Error::other("Original changed; restore cancelled"));
            }
            fs::rename(&temp, &source)?;
            Ok(())
        })();
        if let Err(e) = result {
            let _ = fs::remove_file(&temp);
            return Err(e);
        }
        return Ok(safety);
    }
    Err(io::Error::other("Temporary file collision"))
}

/// Archive the root configuration directory without following symlinks.
pub(crate) fn archive_config(root: &Path) -> io::Result<PathBuf> {
    let root = root.canonicalize()?;
    if !root.is_file() {
        return Err(io::Error::other("Expected root configuration file"));
    }
    let source = root
        .parent()
        .ok_or_else(|| io::Error::other("Missing config directory"))?;
    if source == Path::new("/") {
        return Err(io::Error::other("Refusing to archive filesystem root"));
    }
    let dir = directory()?.join("archives");
    fs::create_dir_all(&dir)?;
    let dir = dir.canonicalize()?;
    if dir.starts_with(source) {
        return Err(io::Error::other("Archive store is inside source directory"));
    }
    let date = std::process::Command::new("date")
        .arg("+%Y-%m-%d_%H-%M-%S")
        .output()?;
    if !date.status.success() {
        return Err(io::Error::other("Cannot obtain archive date"));
    }
    let stamp = String::from_utf8_lossy(&date.stdout);
    for i in 0..1000 {
        let path = dir.join(format!("hyprland.{}.{i:03}.tar.gz", stamp.trim()));
        let mut file = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let result = (|| -> io::Result<()> {
            let mut child = std::process::Command::new("tar")
                .arg("-czf")
                .arg("-")
                .arg("-C")
                .arg(source)
                .arg("--")
                .arg(".")
                .stdout(std::process::Stdio::piped())
                .spawn()?;
            let copy = io::copy(
                &mut child
                    .stdout
                    .take()
                    .ok_or_else(|| io::Error::other("Missing tar output"))?,
                &mut file,
            );
            let status = child.wait()?;
            copy?;
            if !status.success() {
                return Err(io::Error::other("tar failed; archive discarded"));
            }
            file.sync_all()?;
            Ok(())
        })();
        if let Err(e) = result {
            let _ = fs::remove_file(&path);
            return Err(e);
        }
        return Ok(path);
    }
    Err(io::Error::other("Archive name collision"))
}

/// Save an exported configuration without overwriting existing files.
pub(crate) fn save_export(path: &Path, format: &str, content: &str) -> io::Result<()> {
    let extension = match format {
        "lua" => "lua",
        "conf" => "conf",
        _ => return Err(io::Error::other("Unknown export format")),
    };
    if path.extension().and_then(|v| v.to_str()) != Some(extension) {
        return Err(io::Error::other(format!("Expected .{extension} extension")));
    }
    if content.trim().is_empty() {
        return Err(io::Error::other("Empty export"));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    let target = parent.join(
        path.file_name()
            .ok_or_else(|| io::Error::other("Missing filename"))?,
    );
    for i in 0..1000 {
        let temp = parent.join(format!(".hyprmc-export-{}-{i}.tmp", std::process::id()));
        let mut file = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
        {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let result = (|| -> io::Result<()> {
            file.write_all(content.as_bytes())?;
            file.sync_all()?;
            // Atomic publication without replacing any existing path.
            fs::hard_link(&temp, &target)?;
            Ok(())
        })();
        let _ = fs::remove_file(&temp);
        return result;
    }
    Err(io::Error::other("Temporary file collision"))
}

/// Replace an explicitly reviewed export target, preserving a safety copy.
pub(crate) fn replace_export(
    path: &Path,
    format: &str,
    content: &str,
    expected: &[u8],
) -> io::Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    if !matches!(format, "lua" | "conf")
        || path.extension().and_then(|v| v.to_str()) != Some(format)
        || content.trim().is_empty()
    {
        return Err(io::Error::other("Invalid export format or content"));
    }
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(io::Error::other("Expected regular file, not symlink"));
    }
    let target = path.canonicalize()?;
    if fs::read(&target)? != expected {
        return Err(io::Error::other("File changed since preview"));
    }
    let mode = fs::metadata(&target)?.permissions().mode() & 0o777;
    let safety = create(&target)?;
    if fs::read(&safety)? != expected {
        return Err(io::Error::other("File changed during backup"));
    }
    let parent = target
        .parent()
        .ok_or_else(|| io::Error::other("Missing parent"))?;
    for i in 0..1000 {
        let temp = parent.join(format!(".hyprmc-replace-{}-{i}.tmp", std::process::id()));
        let mut file = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
        {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let result = (|| -> io::Result<()> {
            file.write_all(content.as_bytes())?;
            file.set_permissions(fs::Permissions::from_mode(mode))?;
            file.sync_all()?;
            if !fs::symlink_metadata(path)?.is_file()
                || path.canonicalize()? != target
                || fs::read(&target)? != expected
            {
                return Err(io::Error::other("File changed; replacement cancelled"));
            }
            fs::rename(&temp, &target)?;
            Ok(())
        })();
        if let Err(e) = result {
            let _ = fs::remove_file(&temp);
            return Err(e);
        }
        return Ok(safety);
    }
    Err(io::Error::other("Temporary file collision"))
}
