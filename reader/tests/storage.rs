//! Never use the signed-in account. Run in a child with its own home directory.
#![cfg(any(target_os = "macos", windows))]
use ftm_reader::{recording, storage};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path, process::Command};

fn inspect(req: Value) -> Value {
    storage::handle(&req).unwrap()
}
fn overview() -> Value {
    inspect(json!({"op":"storage"}))
}
fn set(update: impl FnOnce(&mut Value)) {
    let previous = overview()["settings"].clone();
    let mut settings = previous.clone();
    update(&mut settings);
    assert_eq!(
        inspect(json!({"op":"storage_policy","previous":previous,"settings":settings})),
        settings
    );
}

#[test]
fn lifecycle() {
    let area = env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("ftm-quota-{}", uuid::Uuid::new_v4()));
    let user = area.join("临时 用户");
    let support = user.join("Library/Application Support");
    fs::create_dir_all(&support).unwrap();
    let run = Command::new(env::current_exe().unwrap())
        .args(["--exact", "isolated", "--ignored", "--nocapture"])
        .current_dir(&area)
        .env("FTM_ISOLATED", &area)
        .env("HOME", &user)
        .env("USERPROFILE", &user)
        .env("LOCALAPPDATA", &support)
        .env("CODEX_HOME", user.join(".codex"))
        .status()
        .unwrap();
    fs::remove_dir_all(area).unwrap();
    assert!(run.success());
}

fn enable(p: &Path) {
    recording::configure(
        &json!({"session_id":"01234567-89ab-4cde-aaaa-123456789abc","action":"enable","cwd":p}),
    )
    .unwrap();
}
fn task(p: &Path, kind: &str, id: u32) -> Result<bool, ftm_reader::Error> {
    recording::handle(
        &json!({"session_id":"01234567-89ab-4cde-aaaa-123456789abc","turn_id":id.to_string(),
        "hook_event_name":kind,"prompt":"继续","cwd":p}),
    )
}

#[test]
#[ignore]
fn isolated() {
    if env::var_os("FTM_ISOLATED").is_none() {
        return;
    }
    let area = env::current_dir().unwrap().canonicalize().unwrap();
    assert_eq!(area, Path::new(&env::var_os("FTM_ISOLATED").unwrap()));
    let user = area.join("临时 用户");
    assert_eq!(env::var_os("HOME").unwrap(), user);
    let records = user.join("Library/Application Support/FileTimeMachineRecords");
    assert!(!records.exists());
    storage::language::set("en").unwrap();
    assert_eq!(storage::language::current(), "en");
    storage::language::set("zh-CN").unwrap();
    assert_eq!(storage::language::current(), "zh-CN");
    let p = area.join("同名 资料");
    fs::create_dir(&p).unwrap();
    let a = p.join("旧稿.txt");
    let b = p.join("素材 甲.txt");
    let original = "第一行\r\n第二行 · 不丢字节\n".as_bytes();
    fs::write(&a, original).unwrap();
    fs::write(&b, original).unwrap();
    fs::write(p.join(".env"), "NO").unwrap();
    fs::write(p.join("credentials.txt"), "NO").unwrap();
    fs::write(p.join("内容受限.txt"), "password = fixture").unwrap();
    let huge = p.join("视频.bin");
    fs::File::create(&huge).unwrap().set_len(10_000_000_000).unwrap();
    assert!(overview()["projects"].as_array().unwrap().is_empty());
    set(|s| s["defaults"]["file"] = json!(1));
    enable(&p);
    let project = overview()["projects"][0].clone();
    assert_eq!(project["logical"], 2 * original.len());
    assert_eq!(project["referenced"], original.len());
    assert_eq!(project["shared"], original.len());
    assert_eq!(project["limited"], 1);
    let id = project["id"].as_str().unwrap();
    let store = records.join(id);
    let objects = store.join("objects");
    assert_eq!(fs::read_dir(&objects).unwrap().count(), 1);
    let state =
        || serde_json::from_slice::<Value>(&fs::read(store.join("exports/recording.json")).unwrap()).unwrap();
    assert!(state()["skipped"]["视频.bin"]
        .as_str()
        .unwrap()
        .contains("10000000000 字节"));
    let begin = |i| task(&p, "UserPromptSubmit", i).unwrap();
    let end = |i| task(&p, "Stop", i).unwrap();
    begin(1);
    fs::write(&b, vec![b'B'; 1_200_000]).unwrap();
    fs::remove_file(&a).unwrap();
    fs::remove_file(p.join("内容受限.txt")).unwrap();
    assert!(end(1));
    begin(2);
    fs::remove_file(&b).unwrap();
    fs::remove_file(&huge).unwrap();
    assert!(end(2));
    begin(3);
    assert!(!end(3));
    let mut book = ftm_reader::Book::native(store.clone(), None, None);
    let catalog = book.handle(&json!({"op":"catalog"})).unwrap();
    let row = &catalog["columns"][2];
    for (a, b, side) in [("before", "after", "A 页"), ("after", "before", "B 页")] {
        let pair = book
            .handle(&json!({"op":"comparison","a":row[a],"b":row[b],"path":"视频.bin"}))
            .unwrap();
        let reason = pair["content_limits"]["视频.bin"].as_str().unwrap();
        assert!(reason.starts_with(side) && reason.contains("10000000000 字节"), "{pair}");
        assert!(pair["diff"].is_null() && pair["diff_error"].is_string());
        assert!(pair["content_limits"].get("内容受限.txt").is_none());
    }
    let list = || inspect(json!({"op":"storage_deleted","id":id}));
    let deleted = list();
    assert_eq!(deleted.as_array().unwrap().len(), 3, "{deleted}");
    let get = |path: &str| {
        let mut row = deleted
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["path"] == path)
            .unwrap()
            .clone();
        row["id"] = json!(id);
        row["op"] = json!("storage_preview");
        row
    };
    let exact = get("旧稿.txt");
    let earlier = get("素材 甲.txt");
    let info = get("视频.bin");
    assert_eq!(info["kind"], "info");
    assert_eq!(info["size"], 10_000_000_000u64);
    assert_eq!(earlier["kind"], "earlier");
    assert_eq!(earlier["size"], 1_200_000);
    assert_eq!(exact["kind"], "exact");
    assert_eq!(
        inspect(exact.clone())["text"].as_str().unwrap().as_bytes(),
        original
    );
    assert!(storage::save_copy(&exact, &p.join("入侵.txt")).is_err());
    assert!(storage::save_copy(&info, &area.join("假视频.bin")).is_err());
    assert!(storage::save_copy(&exact, &store.join("入侵.txt")).is_err());
    #[cfg(unix)]
    {
        let link = area.join("别名");
        std::os::unix::fs::symlink(&p, &link).unwrap();
        assert!(storage::save_copy(&exact, &link.join("入侵.txt")).is_err());
        assert!(!p.join("入侵.txt").exists());
    }
    let dest = area.join("副本.txt");
    storage::save_copy(&earlier, &dest).unwrap();
    assert_eq!(fs::read(&dest).unwrap(), original);
    assert!(storage::save_copy(&exact, &dest).is_err());
    fs::remove_file(&dest).unwrap();
    storage::save_copy(&exact, &dest).unwrap();
    assert_eq!(fs::read(&dest).unwrap(), original);
    println!("删除 · 10 GB 超限、仅信息、较早版本、确切端点、敏感跳过、链接和越界保护通过");
    let set_limit = |field: &str| {
        set(|s| {
            s["defaults"]["file"] = json!(2);
            s["projects"][id] = s["defaults"].clone();
            s["projects"][id][field] = json!(1);
        })
    };
    set_limit("task");
    begin(4);
    fs::write(&b, vec![b'e'; 1_200_000]).unwrap();
    end(4);
    let warning = || state()["skipped"]["素材 甲.txt"].as_str().unwrap().to_owned();
    assert!(warning().contains("单任务"));
    set_limit("project");
    begin(5);
    end(5);
    assert!(warning().contains("单工程"));
    set(|s| {
        s["projects"] = json!({});
        s["total"] = json!(1);
    });
    begin(6);
    end(6);
    assert!(warning().contains("全局"));
    set(|s| {
        s["total"] = json!(0);
        s["reserve"] = json!(100_000_000);
    });
    begin(7);
    end(7);
    assert!(warning().contains("磁盘余量"));
    set(|s| s["defaults"]["stop"] = json!(true));
    assert!(task(&p, "UserPromptSubmit", 8).is_err());
    assert!(state()["warning"].as_str().unwrap().contains("本次未归档"));
    set(|s| s["reserve"] = json!(1));
    begin(8);
    end(8);
    assert!(state()["skipped"].get("素材 甲.txt").is_none());
    assert!(overview()["projects"][0]["referenced"].as_u64().unwrap() >= 1_200_000);
    println!("限额 · 任务、工程、全局、磁盘保留、拒绝、回退重试通过");
    let digest = |bytes: &[u8]| {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let extra = objects.join(digest(b"orphan"));
    let fresh = objects.join(digest(b"new"));
    let used = objects.join(digest(original));
    let damaged = objects.join(digest(b"damaged"));
    fs::write(&extra, b"orphan").unwrap();
    fs::write(&damaged, b"unexpected").unwrap();
    let plan = || inspect(json!({"op":"storage_analyze","id":id}));
    let run = |analysis: &Value, confirm| {
        storage::handle(&json!({"op":"storage_clean","id":id,
        "confirm":confirm,"token":analysis["token"]}))
    };
    let stale = plan();
    assert_eq!(stale["count"], 1);
    assert!(run(&stale, false).is_err());
    fs::write(&fresh, b"new").unwrap();
    assert!(run(&stale, true).is_err());
    let previously_unreferenced = plan();
    begin(9);
    assert!(run(&previously_unreferenced, true).is_err());
    fs::write(p.join("新稿.txt"), b"new").unwrap();
    assert!(end(9));
    assert!(run(&previously_unreferenced, true).is_err());
    let good = plan();
    assert_eq!(good["count"], 1);
    assert!(good["unknown"].as_u64().unwrap() >= 1);
    run(&good, true).unwrap();
    assert!(fresh.exists() && !extra.exists() && used.exists() && damaged.exists());
    assert_eq!(list(), deleted);
    // A revision is still a complete standalone v1 byte stream, even
    // with filesystem sharing. A second project competes for global capacity.
    let mut raw = vec![b'e'; 1_200_000];
    let first = objects.join(digest(&raw));
    for n in 10..=12 {
        begin(n);
        raw[42_000 * n as usize] = b'z';
        if n == 11 {
            raw.extend([b'+'; 65_536])
        }
        if n == 12 {
            raw.truncate(980_000)
        }
        fs::write(&b, &raw).unwrap();
        assert!(end(n));
        assert_eq!(fs::read(objects.join(digest(&raw))).unwrap(), raw);
        assert_eq!(fs::read(&first).unwrap(), vec![b'e'; 1_200_000]);
    }
    let totals = overview();
    assert!(
        totals["projects"][0]["exclusive"].as_u64().unwrap_or(0)
            <= totals["projects"][0]["allocated"].as_u64().unwrap()
    );
    set(|s| {
        s["defaults"]["stop"] = json!(false);
        s["total"] = json!(1);
    });
    let other = area.join("另一个目录/同名 资料");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("新稿.txt"), b"unrelated").unwrap();
    enable(&other);
    let projects = overview()["projects"].clone();
    let second = projects
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] != id)
        .unwrap();
    assert_eq!(second["limited"], 1);
    assert_eq!(second["referenced"], 0);
    assert!(storage::save_copy(&exact, &other.join("入侵.txt")).is_err());
    println!("容量 · 等长、增长、截短版本单独校验，跨工程总量约束与另存隔离通过");
    fs::write(&used, b"broken").unwrap();
    assert!(storage::save_copy(&exact, &area.join("不可恢复")).is_err());
    assert!(list().as_array().unwrap().iter().all(|r| r["kind"] != "exact"));
    println!("清理 · 撤销、并发保留、新引用保护、损坏阻断、确认后二次检查通过");
}
