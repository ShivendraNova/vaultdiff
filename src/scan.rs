use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    modified: SystemTime,
}
fn link(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        m.is_symlink()
    }
}
impl Entry {
    pub fn digest(&self) -> Result<String> {
        let mut file = File::open(&self.path)?;
        let mut h = blake3::Hasher::new();
        let n = io::copy(&mut file, &mut h)?;
        let m = file.metadata()?;
        if n != self.size || m.len() != n || m.modified()? != self.modified {
            return Err(format!("File changed during scan: {:?}", self.name).into());
        }
        Ok(h.finalize().to_hex().to_string())
    }
}
pub fn scan(root: &Path) -> Result<(Vec<Entry>, usize)> {
    if link(&root.symlink_metadata()?) || !root.is_dir() {
        return Err("Choose a regular directory".into());
    }
    let mut dirs = vec![root.to_owned()];
    let mut files = Vec::new();
    let mut skipped = 0;
    while let Some(dir) = dirs.pop() {
        for item in fs::read_dir(dir)? {
            let item = item?;
            let path = item.path();
            let m = item.metadata()?;
            if link(&m) {
                skipped += 1;
                continue;
            }
            if m.is_dir() {
                dirs.push(path);
                continue;
            }
            if !m.is_file() {
                skipped += 1;
                continue;
            }
            let name = path
                .strip_prefix(root)?
                .to_str()
                .ok_or("Non-UTF-8 path")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            files.push(Entry {
                path,
                name,
                size: m.len(),
                modified: m.modified()?,
            });
        }
    }
    files.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    Ok((files, skipped))
}
pub fn save(root: &Path, out: &Path, bytes: &[u8]) -> Result<()> {
    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if parent.canonicalize()?.starts_with(root.canonicalize()?) {
        return Err("Save output outside the scanned folder".into());
    }
    let mut file = File::create_new(out)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}
pub fn main_result(result: Result<bool>) -> std::process::ExitCode {
    match result {
        Ok(changes) => std::process::ExitCode::from(u8::from(changes)),
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::ExitCode::from(2)
        }
    }
}
