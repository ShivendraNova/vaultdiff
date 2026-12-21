use serde_json::Value;
use std::{fs, path::PathBuf, process::Command};
struct Case(PathBuf);
impl Case {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "vaultdiff-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&p).unwrap();
        fs::create_dir(p.join("data")).unwrap();
        Self(p)
    }
    fn write(&self, name: &str, value: &str) {
        fs::write(self.0.join(name), value).unwrap()
    }
    fn run(&self, args: &[&str], code: i32) -> String {
        let r = Command::new(env!("CARGO_BIN_EXE_vaultdiff"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(r.status.code(), Some(code), "{r:?}");
        String::from_utf8(r.stdout).unwrap()
    }
}
impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn roundtrip() {
    let c = Case::new();
    c.write("data/a", "123");
    c.write("data/b", "345");
    c.write("data/c", "gone");
    c.run(&["snapshot", "data", "old.json"], 0);
    c.run(&["verify", "data", "old.json"], 0);
    c.write("data/a", "321");
    fs::rename(c.0.join("data/b"), c.0.join("data/new")).unwrap();
    fs::remove_file(c.0.join("data/c")).unwrap();
    let live = c.run(&["verify", "data", "old.json"], 1);
    let report: Value = serde_json::from_str(&live).unwrap();
    assert_eq!(report["changed"][0]["path"], "a");
    assert_eq!(report["possible_moves"][0]["from"], "b");
    assert_eq!(report["missing"].as_array().unwrap().len(), 2);
    c.run(&["snapshot", "data", "new.json"], 0);
    assert_eq!(live, c.run(&["diff", "old.json", "new.json"], 1))
}
#[test]
fn bad_input() {
    let c = Case::new();
    c.write("bad.json", "{}");
    c.run(&["verify", "data", "bad.json"], 2);
    c.write(
        "bad.json",
        r#"{"format":"vaultdiff-blake3-v1","files":{"../outside":[0,"bad"]}}"#,
    );
    c.run(&["verify", "data", "bad.json"], 2);
}
#[test]
fn protect() {
    let c = Case::new();
    c.run(&["snapshot", "data", "data/report.json"], 2);
    c.write("saved.json", "keep");
    c.run(&["snapshot", "data", "saved.json"], 2);
    assert_eq!(fs::read(c.0.join("saved.json")).unwrap(), b"keep")
}
