//! Exercise the irreversible path only in a throwaway subprocess profile.
#![cfg(any(target_os = "macos", windows))]
use ftm_reader::{
    recording, sha256,
    storage::{self, uninstall::Records},
    Book,
};
use serde_json::json;
use std::{env, fs, path::Path, process::Command};

#[test]
fn uninstall() {
    let root = env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("ftm-uninstall-{}", uuid::Uuid::new_v4()));
    let home = root.join("测试 用户");
    let support = home.join("Library/Application Support");
    fs::create_dir_all(&support).unwrap();
    let result = Command::new(env::current_exe().unwrap())
        .args(["--exact", "sandbox", "--ignored", "--nocapture"])
        .current_dir(&root)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("LOCALAPPDATA", &support)
        .env("CODEX_HOME", home.join(".codex"))
        .env("FTM_SANDBOX", &root)
        .status()
        .unwrap();
    fs::remove_dir_all(root).unwrap();
    assert!(result.success());
}

fn files(path: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn collect(base: &Path, path: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for f in fs::read_dir(path).unwrap() {
            let p = f.unwrap().path();
            if p.is_dir() {
                collect(base, &p, out)
            } else {
                out.insert(
                    p.strip_prefix(base).unwrap().display().to_string(),
                    fs::read(p).unwrap(),
                );
            }
        }
    }
    let mut out = Default::default();
    collect(path, path, &mut out);
    out
}

#[test]
#[ignore]
fn sandbox() {
    let Some(root) = env::var_os("FTM_SANDBOX") else {
        return;
    };
    let root = Path::new(&root);
    let home = root.join("测试 用户");
    assert_eq!(root, env::current_dir().unwrap().canonicalize().unwrap());
    assert_eq!(env::var_os("HOME").unwrap(), home);
    assert_eq!(
        env::var_os("LOCALAPPDATA").unwrap(),
        home.join("Library/Application Support")
    );
    let records = home.join("Library/Application Support/FileTimeMachineRecords");
    assert_eq!(Records::lock().unwrap().summary().unwrap()["projects"], 0);
    assert!(!records.exists());
    let session = "00000000-0000-4000-8000-000000000101";
    let p = root.join("目录 甲/工程");
    let b = root.join("目录 乙/工程");
    for path in [&p, &b] {
        fs::create_dir_all(path.join(".git")).unwrap();
        fs::write(path.join(".git/index"), "untouched").unwrap();
        fs::write(path.join("正文.txt"), "第一轮\r\n").unwrap();
        recording::configure(&json!({"session_id":session,"action":"enable","cwd":path})).unwrap();
    }
    let event = |name| {
        recording::handle(
            &json!({"session_id":session,"turn_id":"a","hook_event_name":name,"prompt":"写入","cwd":p}),
        )
        .unwrap()
    };
    event("UserPromptSubmit");
    assert!(Records::lock().is_err());
    fs::write(p.join("正文.txt"), "第二轮\n").unwrap();
    assert!(event("Stop"));
    recording::configure(&json!({"session_id":session,"action":"pause","cwd":p})).unwrap();
    let previous = storage::handle(&json!({"op":"storage"})).unwrap()["settings"].clone();
    storage::handle(&json!({"op":"storage_policy","previous":previous,"settings":previous})).unwrap();
    let snapshot = || Records::lock().unwrap().summary().unwrap();
    let info = snapshot();
    assert_eq!(info["projects"], 2);
    assert_eq!(info["rounds"], 3);
    assert!(info["bytes"].as_u64().unwrap() > 0);
    let id = sha256(p.as_os_str().as_encoded_bytes());
    let repo = records.join(&id);
    let one = repo.join("objects").join(sha256("第一轮\r\n".as_bytes()));
    let external = root.join("手工备份");
    fs::create_dir(&external).unwrap();
    fs::copy(&one, external.join("保留")).unwrap();
    let info = snapshot(); // APFS may share blocks with the manually copied file.
    let pristine = files(&records);
    let original = files(&p);
    let held = Records::lock().unwrap();
    #[cfg(unix)]
    assert!(Records::lock().is_err());
    assert!(held.prepare(&info, Some(&records)).is_err());
    assert!(held.prepare(&info, Some(&b)).is_err());
    assert!(held.prepare(&info, Some(&p.join(".git"))).is_err());
    assert!(held.prepare(&info, Some(&root.join("缺失"))).is_err());
    assert!(held.prepare(&json!({}), None).is_err());
    drop(held.prepare(&info, None).unwrap());
    assert_eq!(pristine, files(&records));
    drop(held);
    println!("两个同名工程三轮，写入占用、无确认、导出越界、取消均未删除");
    let private = repo.join("exports/私人备份.md");
    fs::write(&private, "手工资料").unwrap();
    assert!(Records::lock().unwrap().summary().is_err());
    fs::remove_file(&private).unwrap();
    let link = root.join("硬链接");
    fs::hard_link(&one, &link).unwrap();
    assert!(Records::lock().unwrap().summary().is_err());
    fs::remove_file(&link).unwrap();
    #[cfg(unix)]
    {
        let bad = repo.join("objects").join("a".repeat(64));
        std::os::unix::fs::symlink(&p, &bad).unwrap();
        assert!(Records::lock().unwrap().summary().is_err());
        fs::remove_file(bad).unwrap();
        let linked = root.join("指向工程");
        std::os::unix::fs::symlink(&b, &linked).unwrap();
        assert!(Records::lock().unwrap().prepare(&info, Some(&linked)).is_err());
    }
    let bytes = fs::read(&one).unwrap();
    fs::write(&one, "损坏").unwrap();
    let bad = snapshot();
    let held = Records::lock().unwrap();
    assert!(held.prepare(&info, None).is_err());
    assert!(held.prepare(&bad, None).is_err());
    drop(held);
    fs::write(&one, bytes).unwrap();
    let info = snapshot();
    let held = Records::lock().unwrap();
    let purge = held.prepare(&info, None).unwrap();
    fs::write(&private, "changed").unwrap();
    assert!(purge.remove().is_err());
    fs::remove_file(&private).unwrap();
    drop(held);
    assert_eq!(pristine, files(&records));
    println!("导出夹杂、硬链接、软链接、旧清单、损坏原文、执行前突变均受保护");
    let sibling = records.join("自存备份.zip");
    fs::write(&sibling, "私人").unwrap();
    let current = snapshot();
    let held = Records::lock().unwrap();
    let interrupted = held.prepare(&current, Some(&external)).unwrap();
    interrupted.recheck().unwrap();
    fs::remove_file(interrupted.backup.as_ref().unwrap().join("storage-policy.json")).unwrap();
    assert!(interrupted.recheck().is_err());
    assert!(interrupted.remove().is_err());
    assert_eq!(held.summary().unwrap(), current);
    let purge = held.prepare(&current, Some(&external)).unwrap();
    let backup = purge.backup.clone().unwrap();
    assert_eq!(pristine, files(&backup));
    purge.remove().unwrap();
    drop(held);
    assert_eq!(snapshot()["projects"], 0);
    assert_eq!(files(&records).len(), 1);
    assert_eq!(fs::read_to_string(&sibling).unwrap(), "私人");
    assert_eq!(files(&p), original);
    assert_eq!(fs::read_to_string(external.join("保留")).unwrap(), "第一轮\r\n");
    assert_eq!(pristine, files(&backup));
    let mut book = Book::new(backup.join(id), None, None);
    assert!(book.handle(&json!({"op":"catalog"})).is_ok());
    println!("导出逐字节一致、备份可独立打开，工程、Git、自存文件、外部历史保持不变");
}
