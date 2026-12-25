//! Flat backup store. No original configuration is modified.
use std::{fs, io::{self, Write}, path::{Path, PathBuf}, os::unix::fs::OpenOptionsExt};

pub(crate) fn directory() -> io::Result<PathBuf> {
    let base=std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p|p.is_absolute())
        .or_else(||std::env::var_os("HOME").map(|h|PathBuf::from(h).join(".local/state")))
        .ok_or_else(||io::Error::other("No state directory"))?;
    Ok(base.join("hyprmc/backups"))
}

pub(crate) fn create(source: &Path) -> io::Result<PathBuf> {
    let source=source.canonicalize()?;
    if !source.is_file(){return Err(io::Error::other("Expected regular file"));}
    let data=fs::read(&source)?;
    let dir=directory()?;
    fs::create_dir_all(&dir)?;
    let date=std::process::Command::new("date").arg("+%Y-%m-%d_%H-%M-%S").output()?;
    if !date.status.success(){return Err(io::Error::other("Cannot obtain backup date"));}
    let stamp=String::from_utf8_lossy(&date.stdout);
    let name=source.file_name().ok_or_else(||io::Error::other("Missing filename"))?.to_string_lossy();
    for i in 0..1000 {
        let path=dir.join(format!("{name}.{}.{i:03}.bak",stamp.trim()));
        let mut file=match fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path){
            Ok(f)=>f,Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e)
        };
        let meta=path.with_extension("bak.json");
        let result=(||->io::Result<()>{
            file.write_all(&data)?;file.sync_all()?;
            let mut m=fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&meta)?;
            let json=serde_json::to_vec(&serde_json::json!({"source":source.to_str().ok_or_else(||io::Error::other("Non-UTF8 source path"))?})).map_err(io::Error::other)?;
            if let Err(e)=m.write_all(&json).and_then(|_|m.sync_all()){let _=fs::remove_file(&meta);return Err(e);}
            Ok(())
        })();
        if let Err(e)=result{let _=fs::remove_file(&path);return Err(e);}
        return Ok(path);
    }
    Err(io::Error::other("Backup name collision"))
}

pub(crate) fn list() -> io::Result<Vec<PathBuf>> {
    let entries=match fs::read_dir(directory()?){Ok(v)=>v,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(vec![]),Err(e)=>return Err(e)};
    let mut files=Vec::new();
    for entry in entries {let e=entry?;if e.file_type()?.is_file() && e.path().extension().is_some_and(|x|x=="bak"){files.push(e.path());}}
    files.sort();Ok(files)
}

pub(crate) fn delete(name: &str) -> io::Result<()> {
    let p=Path::new(name);
    if p.file_name().and_then(|n|n.to_str())!=Some(name) || p.extension().is_none_or(|x|x!="bak"){return Err(io::Error::other("Expected backup filename only"));}
    let path=directory()?.join(p);
    if !fs::symlink_metadata(&path)?.file_type().is_file(){return Err(io::Error::other("Not a regular backup"));}
    fs::remove_file(&path)?;
    match fs::remove_file(path.with_extension("bak.json")){Ok(())=>Ok(()),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e)}
}
