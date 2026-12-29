use std::process::{Child, Command};

use serde_json::{Value, json};

/// 비밀값처럼 생긴 것을 명령줄에 넣고 기다리는 프로세스.
fn waiting() -> Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "wait_here", "--nocapture", "--skip"])
        .arg(format!("--password={}", "hunter2".repeat(2)))
        .env("PROCESSES_RPC_WAIT", "1")
        .spawn()
        .unwrap()
}

#[test]
fn wait_here() {
    if std::env::var_os("PROCESSES_RPC_WAIT").is_some() {
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
}

async fn call(method: &str, args: Value) -> Result<Value, String> {
    let rpc = tting_task_manager_processes::rpc();
    rpc.call(method, args).await.map_err(|e| e.to_string())
}

fn find(list: &Value, pid: u32) -> Option<Value> {
    let all = list["items"].as_array().unwrap();
    all.iter().find(|p| p["pid"] == pid).cloned()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_process_is_listed_without_secrets_and_ended() {
    let mut child = waiting();
    let pid = child.id();
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    let list = call("process.list", json!({})).await.unwrap();
    let p = find(&list, pid).expect("in the list");
    let cmd = p["cmd"].as_str().unwrap();
    assert!(
        cmd.contains("wait_here") && !cmd.contains("hunter2"),
        "{cmd}"
    );
    assert!(list["machine"]["mem_total"].as_u64().unwrap() > 0);

    let target = json!({"pid": pid, "started": p["started"]});
    let d = call("process.detail", target.clone()).await.unwrap();
    assert_eq!(d["slow"], false);

    let waited = std::thread::spawn(move || child.wait().unwrap());
    let done = call("process.end", json!({"targets": [target], "force": true})).await;
    assert_eq!(done.unwrap()["items"][0]["outcome"], "ended");
    waited.join().unwrap();
    let list = call("process.list", json!({})).await.unwrap();
    assert!(
        find(&list, pid).is_none(),
        "the list is read again after ending"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn this_app_is_neither_ended_nor_slowed() {
    let me = std::process::id();
    let list = call("process.list", json!({})).await.unwrap();
    let t = json!([{"pid": me, "started": find(&list, me).unwrap()["started"]}]);
    let done = call(
        "process.end",
        json!({"targets": t, "children": true, "force": true}),
    )
    .await;
    assert_eq!(done.unwrap()["items"][0]["outcome"], "guarded");
    assert!(
        call("process.slow", json!({"targets": t, "on": true}))
            .await
            .is_err()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_load_is_only_three_numbers() {
    let load = call("process.load", json!({})).await.unwrap();
    let cpu = load["cpu"].as_f64().unwrap();
    assert!((0.0..=100.0).contains(&cpu), "{load}");
    let (total, used) = (&load["mem_total"], &load["mem_used"]);
    assert!(used.as_u64().unwrap() > 0 && used.as_u64() <= total.as_u64());
    assert_eq!(load.as_object().unwrap().len(), 3);
}

#[tokio::test]
async fn bad_arguments_are_refused() {
    for (m, a) in [
        ("process.end", json!({"targets": []})),
        ("process.slow", json!({"targets": [], "on": true})),
        ("process.holders", json!({"path": "notes.txt"})),
    ] {
        assert!(call(m, a).await.is_err(), "{m}");
    }
}
