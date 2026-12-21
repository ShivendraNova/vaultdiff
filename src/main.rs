#![forbid(unsafe_code)]
mod scan;
use scan::*;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs::File, io::Read, path::Path, process::ExitCode};
type Index = BTreeMap<String, (u64, String)>;
const LIMIT: u64 = 128 * 1024 * 1024;
fn snapshot(root: &Path) -> Result<Index> {
    let (files, skipped) = scan(root)?;
    if skipped > 0 {
        return Err(
            format!("Refusing incomplete snapshot: {skipped} links or special files").into(),
        );
    }
    let mut index = Index::new();
    for f in files {
        let hash = f.digest()?;
        index.insert(f.name, (f.size, hash));
    }
    Ok(index)
}
fn load(path: &Path) -> Result<Index> {
    let f = File::open(path)?;
    if !f.metadata()?.is_file() {
        return Err("Expected a regular manifest file".into());
    }
    let mut buf = Vec::new();
    f.take(LIMIT + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > LIMIT {
        return Err("Manifest exceeds 128 MiB".into());
    }
    let mut doc: Value = serde_json::from_slice(&buf)?;
    if doc["format"] != "vaultdiff-blake3-v1" {
        return Err("Unsupported manifest".into());
    }
    let index: Index = serde_json::from_value(doc["files"].take())?;
    for (name, (_, hash)) in &index {
        if name.split('/').any(|c| matches!(c, "" | "." | ".."))
            || name.contains('\0')
            || blake3::Hash::from_hex(hash).is_err()
        {
            return Err("Invalid manifest entry".into());
        }
    }
    Ok(index)
}
fn diff(old: &Index, new: &Index) -> Value {
    let mut missing = vec![];
    let mut changed = vec![];
    let mut added = vec![];
    let mut moves = vec![];
    let mut removed_by_hash = BTreeMap::new();
    let mut new_by_hash = BTreeMap::new();
    for (path, sig) in old {
        match new.get(path) {
            None => {
                missing.push(path);
                removed_by_hash
                    .entry(sig)
                    .or_insert_with(Vec::new)
                    .push(path)
            }
            Some(now) if now != sig => changed.push(json!({"path":path,"before":sig,"after":now})),
            _ => {}
        }
    }
    for (path, sig) in new {
        if !old.contains_key(path) {
            added.push(path);
            new_by_hash.entry(sig).or_insert_with(Vec::new).push(path)
        }
    }
    for (sig, from) in removed_by_hash {
        if let Some(to) = new_by_hash.get(sig)
            && from.len() == 1
            && to.len() == 1
        {
            moves.push(json!({"from":from[0],"to":to[0]}))
        }
    }
    json!({"matches":missing.is_empty()&&added.is_empty()&&changed.is_empty(),"missing":missing,"added":added,"changed":changed,"possible_moves":moves,"baseline_files":old.len(),"current_files":new.len()})
}
fn run() -> Result<bool> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let usage = "vaultdiff snapshot DIR NEW.json | verify DIR BASE.json | diff OLD.json NEW.json";
    if args.len() == 1 && args[0] == "--help" {
        println!("{usage}");
        return Ok(false);
    }
    let [cmd, a, b] = args.as_slice() else {
        return Err(usage.into());
    };
    let a = Path::new(a);
    let b = Path::new(b);
    let report = match cmd.to_str() {
        Some("snapshot") => {
            let index = snapshot(a)?;
            let data =
                serde_json::to_vec_pretty(&json!({"format":"vaultdiff-blake3-v1","files":index}))?;
            if data.len() as u64 > LIMIT {
                return Err("Split this folder into smaller snapshots".into());
            }
            save(a, b, &data)?;
            println!("Recorded {} files", index.len());
            return Ok(false);
        }
        Some("verify") => diff(&load(b)?, &snapshot(a)?),
        Some("diff") => diff(&load(a)?, &load(b)?),
        _ => return Err(usage.into()),
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(report["matches"] != true)
}
fn main() -> ExitCode {
    main_result(run())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn files(names: &[&str]) -> Index {
        names
            .iter()
            .map(|s| (s.to_string(), (1, "same".into())))
            .collect()
    }
    #[test]
    fn ambiguous() {
        assert_eq!(
            diff(&files(&["a", "b"]), &files(&["c"]))["possible_moves"],
            json!([])
        )
    }
    #[test]
    fn missing() {
        assert_eq!(diff(&files(&["a"]), &files(&[]))["missing"], json!(["a"]))
    }
    #[test]
    fn matching() {
        assert_eq!(diff(&files(&["a"]), &files(&["a"]))["matches"], true)
    }
}
