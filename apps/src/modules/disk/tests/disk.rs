//! 폴더 공유하기 · 그만두기와 목록. 공유하지 않은 폴더와 그 밖으로 나가는 경로는 읽지 못한다.

use std::path::Path;

use serde_json::{Value, json};
use tting_task_manager_base::AppError;
use tting_task_manager_server_kit::as_screen;
use tting_task_manager_testkit::TestCtx;

const CONFIG: &str = "workspaces:\n  - name: acme\n    projects: []\n";

async fn env() -> TestCtx {
    let t = TestCtx::sqlite(CONFIG).await;
    std::fs::create_dir_all(&t.paths().home).unwrap();
    std::fs::write(t.paths().config_file(), CONFIG).unwrap();
    t
}

async fn rpc(t: &TestCtx, m: &str, a: Value) -> Result<Value, AppError> {
    as_screen(tting_task_manager_disk::rpc(t.ctx.clone()).call(m, a)).await
}

fn tree(root: &Path) {
    std::fs::create_dir_all(root.join("src/billing")).unwrap();
    std::fs::write(root.join("README.md"), "hello").unwrap();
    std::fs::write(root.join(".env"), "x").unwrap();
    std::fs::write(root.join("src/app.ts"), "export {}").unwrap();
}

fn names(v: &Value) -> Vec<String> {
    v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn grant_lists_folders_first_and_revoke_closes_the_folder() {
    let t = env().await;
    let outside = tempfile::tempdir().unwrap();
    tree(outside.path());
    let path = outside.path().to_string_lossy().to_string();

    // 기본 폴더는 공유하지 않아도 늘 첫 줄에 있다
    let first = rpc(&t, "disk.roots", json!({})).await.unwrap();
    assert_eq!(first["items"].as_array().unwrap().len(), 1);
    assert_eq!(first["items"][0]["builtin"], true);
    let root = rpc(&t, "disk.grant", json!({"path": path})).await.unwrap();
    let root_path = root["path"].as_str().unwrap().to_string();
    // 같은 폴더를 다시 공유해도 한 줄이다
    rpc(&t, "disk.grant", json!({"path": path})).await.unwrap();
    let roots = rpc(&t, "disk.roots", json!({})).await.unwrap();
    assert_eq!(roots["items"].as_array().unwrap().len(), 2);
    assert_eq!(roots["items"][1]["exists"], true);
    assert_eq!(roots["items"][1]["builtin"], false);

    let top = rpc(&t, "disk.list", json!({"root": root_path}))
        .await
        .unwrap();
    assert_eq!(names(&top), ["src", ".env", "README.md"]);
    assert_eq!(top["items"][0]["kind"], "dir");
    assert_eq!(top["items"][1]["hidden"], true);
    assert_eq!(top["items"][2]["size"], 5);

    let sub = rpc(&t, "disk.list", json!({"root": root_path, "dir": "src"}))
        .await
        .unwrap();
    assert_eq!(names(&sub), ["billing", "app.ts"]);
    assert_eq!(sub["dir"], "src");

    rpc(&t, "disk.revoke", json!({"path": root_path}))
        .await
        .unwrap();
    let closed = rpc(&t, "disk.list", json!({"root": root_path}))
        .await
        .unwrap_err();
    assert_eq!(closed.key(), Some("server.error.disk_not_allowed"));
}

#[tokio::test]
async fn paths_that_leave_the_folder_are_refused() {
    let t = env().await;
    let outside = tempfile::tempdir().unwrap();
    let shared = outside.path().join("shared");
    let secret = outside.path().join("secret");
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::create_dir_all(&secret).unwrap();
    let root = rpc(&t, "disk.grant", json!({"path": shared.to_string_lossy()}))
        .await
        .unwrap();
    let root_path = root["path"].as_str().unwrap().to_string();

    let up = rpc(
        &t,
        "disk.list",
        json!({"root": root_path, "dir": "../secret"}),
    )
    .await
    .unwrap_err();
    assert_eq!(up.key(), Some("server.error.disk_not_allowed"));

    let other = rpc(&t, "disk.list", json!({"root": secret.to_string_lossy()}))
        .await
        .unwrap_err();
    assert_eq!(other.key(), Some("server.error.disk_not_allowed"));
}

#[cfg(unix)] // cfg-allow: 링크를 권한 없이 만들 수 있는 곳이 Unix 뿐이다
#[tokio::test]
async fn a_link_that_points_outside_is_not_followed() {
    let t = env().await;
    let outside = tempfile::tempdir().unwrap();
    let shared = outside.path().join("shared");
    let secret = outside.path().join("secret");
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::create_dir_all(&secret).unwrap();
    std::os::unix::fs::symlink(&secret, shared.join("door")).unwrap();
    let root = rpc(&t, "disk.grant", json!({"path": shared.to_string_lossy()}))
        .await
        .unwrap();
    let root_path = root["path"].as_str().unwrap().to_string();

    let through = rpc(&t, "disk.list", json!({"root": root_path, "dir": "door"}))
        .await
        .unwrap_err();
    assert_eq!(through.key(), Some("server.error.disk_not_allowed"));

    let key = secret.join("key.txt");
    std::fs::write(&key, "k").unwrap();
    std::os::unix::fs::symlink(&key, shared.join("note.txt")).unwrap();
    std::fs::write(shared.join("own.txt"), "own").unwrap();
    std::os::unix::fs::symlink(shared.join("own.txt"), shared.join("near.txt")).unwrap();
    for (method, args) in [
        ("disk.read", json!({"root": root_path, "path": "note.txt"})),
        (
            "disk.write",
            json!({"root": root_path, "path": "note.txt", "text": "x"}),
        ),
    ] {
        let err = rpc(&t, method, args).await.unwrap_err();
        assert_eq!(err.key(), Some("server.error.disk_not_allowed"), "{method}");
    }
    assert_eq!(std::fs::read_to_string(&key).unwrap(), "k");
    let near = rpc(
        &t,
        "disk.read",
        json!({"root": root_path, "path": "near.txt"}),
    )
    .await
    .unwrap();
    assert_eq!(near["text"], "own");
}

#[tokio::test]
async fn the_setup_folder_cannot_be_shared() {
    let t = env().await;
    let home = t.paths().home.to_string_lossy().to_string();
    let err = rpc(&t, "disk.grant", json!({"path": home}))
        .await
        .unwrap_err();
    assert_eq!(err.key(), Some("server.error.project_folder_inside"));
    let none = rpc(&t, "disk.grant", json!({"path": "/no/such/folder"}))
        .await
        .unwrap_err();
    assert_eq!(none.key(), Some("server.error.project_folder_missing"));
}

async fn shared(t: &TestCtx, dir: &Path) -> String {
    let root = rpc(t, "disk.grant", json!({"path": dir.to_string_lossy()}))
        .await
        .unwrap();
    root["path"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn create_and_rename_never_overwrite() {
    let t = env().await;
    let outside = tempfile::tempdir().unwrap();
    tree(outside.path());
    let root = shared(&t, outside.path()).await;

    rpc(
        &t,
        "disk.create",
        json!({"root": root, "name": "notes", "kind": "dir"}),
    )
    .await
    .unwrap();
    rpc(
        &t,
        "disk.create",
        json!({"root": root, "dir": "notes", "name": "todo.md", "kind": "file"}),
    )
    .await
    .unwrap();
    assert!(Path::new(&root).join("notes/todo.md").is_file());
    let dup = rpc(
        &t,
        "disk.create",
        json!({"root": root, "name": "README.md", "kind": "file"}),
    )
    .await
    .unwrap_err();
    assert_eq!(dup.key(), Some("server.error.disk_exists"));
    assert_eq!(
        std::fs::read_to_string(Path::new(&root).join("README.md")).unwrap(),
        "hello"
    );

    rpc(
        &t,
        "disk.rename",
        json!({"root": root, "path": "notes/todo.md", "name": "done.md"}),
    )
    .await
    .unwrap();
    assert!(Path::new(&root).join("notes/done.md").is_file());
    let taken = rpc(
        &t,
        "disk.rename",
        json!({"root": root, "path": "notes", "name": "src"}),
    )
    .await
    .unwrap_err();
    assert_eq!(taken.key(), Some("server.error.disk_exists"));
    for bad in ["", "..", "a/b", "a\\b"] {
        let err = rpc(
            &t,
            "disk.rename",
            json!({"root": root, "path": "notes", "name": bad}),
        )
        .await
        .unwrap_err();
        assert_eq!(err.key(), Some("server.error.disk_name"), "{bad}");
    }
}

#[tokio::test]
async fn copy_keeps_both_and_move_refuses_to_overwrite_or_nest() {
    let t = env().await;
    let outside = tempfile::tempdir().unwrap();
    tree(outside.path());
    let root = shared(&t, outside.path()).await;
    let at = |p: &str| Path::new(&root).join(p);

    // 같은 자리에 복사하면 이름에 번호가 붙는다
    rpc(
        &t,
        "disk.transfer",
        json!({"root": root, "paths": ["README.md", "src"], "to_dir": "", "copy": true}),
    )
    .await
    .unwrap();
    assert!(at("README 2.md").is_file());
    assert!(at("src 2/billing").is_dir());
    assert!(at("src 2/app.ts").is_file());

    rpc(
        &t,
        "disk.transfer",
        json!({"root": root, "paths": ["README 2.md"], "to_dir": "src"}),
    )
    .await
    .unwrap();
    assert!(at("src/README 2.md").is_file());
    assert!(!at("README 2.md").exists());

    std::fs::write(at("app.ts"), "top").unwrap();
    let clash = rpc(
        &t,
        "disk.transfer",
        json!({"root": root, "paths": ["app.ts"], "to_dir": "src"}),
    )
    .await
    .unwrap_err();
    assert_eq!(clash.key(), Some("server.error.disk_exists"));
    assert_eq!(
        std::fs::read_to_string(at("src/app.ts")).unwrap(),
        "export {}"
    );

    let nest = rpc(
        &t,
        "disk.transfer",
        json!({"root": root, "paths": ["src"], "to_dir": "src/billing"}),
    )
    .await
    .unwrap_err();
    assert_eq!(nest.key(), Some("server.error.disk_into_itself"));
}

#[tokio::test]
async fn items_outside_the_shared_folder_cannot_be_changed() {
    let t = env().await;
    let outside = tempfile::tempdir().unwrap();
    let share = outside.path().join("shared");
    let secret = outside.path().join("secret");
    std::fs::create_dir_all(&share).unwrap();
    std::fs::create_dir_all(&secret).unwrap();
    std::fs::write(secret.join("key.txt"), "k").unwrap();
    let root = shared(&t, &share).await;

    for (method, args) in [
        (
            "disk.rename",
            json!({"root": root, "path": "../secret/key.txt", "name": "x"}),
        ),
        (
            "disk.trash",
            json!({"root": root, "paths": ["../secret/key.txt"]}),
        ),
        (
            "disk.transfer",
            json!({"root": root, "paths": ["../secret/key.txt"], "to_dir": ""}),
        ),
        (
            "disk.create",
            json!({"root": root, "dir": "../secret", "name": "x", "kind": "file"}),
        ),
        (
            "disk.path",
            json!({"root": root, "path": "../secret/key.txt"}),
        ),
        // 공유한 폴더 자신은 이름을 바꾸거나 버리지 못한다
        ("disk.trash", json!({"root": root, "paths": [""]})),
    ] {
        let err = rpc(&t, method, args).await.unwrap_err();
        assert_eq!(err.key(), Some("server.error.disk_not_allowed"), "{method}");
    }
    assert_eq!(
        std::fs::read_to_string(secret.join("key.txt")).unwrap(),
        "k"
    );
}

#[tokio::test]
async fn the_default_folder_is_always_open_and_text_files_are_read_and_written() {
    let t = env().await;
    let roots = rpc(&t, "disk.roots", json!({})).await.unwrap();
    let desk = roots["items"][0]["path"].as_str().unwrap().to_string();
    assert!(
        Path::new(&desk)
            .starts_with(tting_task_manager_platform::canonicalize(&t.paths().home).unwrap())
    );

    rpc(
        &t,
        "disk.create",
        json!({"root": desk, "name": "note.txt", "kind": "file"}),
    )
    .await
    .unwrap();
    let empty = rpc(&t, "disk.read", json!({"root": desk, "path": "note.txt"}))
        .await
        .unwrap();
    assert_eq!(empty["text"], "");

    let saved = rpc(&t, "disk.write", json!({"root": desk, "path": "note.txt", "text": "안녕", "expect_ms": empty["modified_ms"]}))
        .await
        .unwrap();
    let back = rpc(&t, "disk.read", json!({"root": desk, "path": "note.txt"}))
        .await
        .unwrap();
    assert_eq!(back["text"], "안녕");
    assert_eq!(back["modified_ms"], saved["modified_ms"]);

    // 읽은 뒤에 디스크에서 바뀐 파일은 덮어쓰지 않는다
    let stale = saved["modified_ms"].as_u64().unwrap() - 1;
    let lost = rpc(
        &t,
        "disk.write",
        json!({"root": desk, "path": "note.txt", "text": "x", "expect_ms": stale}),
    )
    .await
    .unwrap_err();
    assert_eq!(lost.key(), Some("server.error.disk_changed"));
    assert_eq!(
        std::fs::read_to_string(Path::new(&desk).join("note.txt")).unwrap(),
        "안녕"
    );

    // 기본 폴더는 공유를 그만둘 수 없다
    rpc(&t, "disk.revoke", json!({"path": desk})).await.unwrap();
    assert_eq!(
        rpc(&t, "disk.roots", json!({})).await.unwrap()["items"][0]["path"],
        desk
    );
}

#[tokio::test]
async fn files_that_are_not_text_or_do_not_exist_are_not_opened() {
    let t = env().await;
    let roots = rpc(&t, "disk.roots", json!({})).await.unwrap();
    let desk = roots["items"][0]["path"].as_str().unwrap().to_string();
    std::fs::write(
        Path::new(&desk).join("image.bin"),
        [0xff_u8, 0xfe, 0x00, 0x80],
    )
    .unwrap();
    std::fs::create_dir(Path::new(&desk).join("folder")).unwrap();

    for path in ["image.bin", "folder"] {
        let err = rpc(&t, "disk.read", json!({"root": desk, "path": path}))
            .await
            .unwrap_err();
        assert_eq!(err.key(), Some("server.error.disk_not_text"), "{path}");
    }
    // 없는 파일에는 쓰지 않는다 (만들기는 disk.create 가 한다)
    let none = rpc(
        &t,
        "disk.write",
        json!({"root": desk, "path": "none.txt", "text": "x"}),
    )
    .await
    .unwrap_err();
    assert_eq!(none.key(), Some("server.error.project_folder_missing"));
}

#[tokio::test]
async fn sharing_moving_and_deleting_are_only_for_the_person_at_the_screen() {
    let t = env().await;
    let outside = tempfile::tempdir().unwrap();
    tree(outside.path());
    let root = shared(&t, outside.path()).await;
    let all = tting_task_manager_disk::rpc(t.ctx.clone());
    for (method, args) in [
        ("disk.grant", json!({"path": root})),
        ("disk.revoke", json!({"path": root})),
        (
            "disk.transfer",
            json!({"root": root, "paths": ["README.md"], "to_dir": "src"}),
        ),
        ("disk.trash", json!({"root": root, "paths": ["README.md"]})),
    ] {
        let err = all.call(method, args).await.unwrap_err();
        assert_eq!(err.key(), Some("server.error.screen_only"), "{method}");
    }
    assert!(Path::new(&root).join("README.md").is_file());
    // 플러그인과 AI 도구는 앱 안에서 부른다
    all.call("disk.read", json!({"root": root, "path": "README.md"}))
        .await
        .unwrap();
}

#[cfg(unix)] // cfg-allow: 링크를 권한 없이 만들 수 있는 곳이 Unix 뿐이다
#[tokio::test]
async fn a_shared_folder_that_later_leads_to_the_setup_folder_is_closed() {
    let t = env().await;
    let home = tting_task_manager_platform::canonicalize(&t.paths().home).unwrap();
    let outside = tempfile::tempdir().unwrap();
    let share = outside.path().join("work");
    std::fs::create_dir(&share).unwrap();
    let root = shared(&t, &share).await;
    std::fs::remove_dir(&share).unwrap();
    std::os::unix::fs::symlink(&home, &share).unwrap();

    let list = json!({"root": root});
    let err = rpc(&t, "disk.list", list).await.unwrap_err();
    assert_eq!(err.key(), Some("server.error.disk_not_allowed"));
    let roots = rpc(&t, "disk.roots", json!({})).await.unwrap();
    assert_eq!(roots["items"][1]["exists"], false);

    // 설정 파일에 셋업 폴더를 품은 폴더를 직접 적어도 열리지 않는다
    let above = home.parent().unwrap().to_string_lossy().to_string();
    std::fs::write(
        t.paths().config_file(),
        format!("{CONFIG}folders:\n  - path: {above}\n"),
    )
    .unwrap();
    t.ctx.reload_config().unwrap();
    let err = rpc(&t, "disk.list", json!({"root": above}))
        .await
        .unwrap_err();
    assert_eq!(err.key(), Some("server.error.disk_not_allowed"));
}

#[tokio::test]
async fn a_write_keeps_what_it_does_not_know() {
    let t = env().await;
    let roots = rpc(&t, "disk.roots", json!({})).await.unwrap();
    let desk = roots["items"][0]["path"].as_str().unwrap().to_string();
    let at = |p: &str| Path::new(&desk).join(p);
    std::fs::write(at("note.txt"), "first").unwrap();
    std::fs::write(at("logo.png"), [0x89_u8, 0x50, 0xff, 0xfe]).unwrap();

    let blind = json!({"root": desk, "path": "note.txt", "text": "x"});
    let err = rpc(&t, "disk.write", blind).await.unwrap_err();
    assert_eq!(err.key(), Some("server.error.disk_changed"));
    let picture = rpc(&t, "disk.list", json!({"root": desk})).await.unwrap();
    let ms = &picture["items"][0]["modified_ms"];
    let over = json!({"root": desk, "path": "logo.png", "text": "x", "expect_ms": ms});
    let err = rpc(&t, "disk.write", over).await.unwrap_err();
    assert_eq!(err.key(), Some("server.error.disk_not_text"));

    let read = rpc(&t, "disk.read", json!({"root": desk, "path": "note.txt"}))
        .await
        .unwrap();
    let big = json!({"root": desk, "path": "note.txt", "text": "x".repeat(1024 * 1024 + 1), "expect_ms": read["modified_ms"]});
    let err = rpc(&t, "disk.write", big).await.unwrap_err();
    assert_eq!(err.key(), Some("server.error.disk_too_big"));
    assert_eq!(std::fs::read_to_string(at("note.txt")).unwrap(), "first");
    let next = json!({"root": desk, "path": "note.txt", "text": "second", "expect_ms": read["modified_ms"]});
    rpc(&t, "disk.write", next).await.unwrap();
    assert_eq!(std::fs::read_to_string(at("note.txt")).unwrap(), "second");
    // 옆에 써 둔 것은 남지 않는다
    assert_eq!(std::fs::read_dir(&desk).unwrap().count(), 2);
}

#[tokio::test]
async fn several_files_move_together_or_not_at_all_and_a_name_can_change_its_case() {
    let t = env().await;
    let outside = tempfile::tempdir().unwrap();
    tree(outside.path());
    let root = shared(&t, outside.path()).await;
    let at = |p: &str| Path::new(&root).join(p);
    std::fs::write(at("app.ts"), "top").unwrap();
    let both = json!({"root": root, "paths": ["README.md", "app.ts"], "to_dir": "src"});
    let err = rpc(&t, "disk.transfer", both).await.unwrap_err();
    assert_eq!(err.key(), Some("server.error.disk_exists"));
    assert!(at("README.md").is_file() && !at("src/README.md").exists());

    let lower = json!({"root": root, "path": "README.md", "name": "readme.md"});
    rpc(&t, "disk.rename", lower).await.unwrap();
    let top = rpc(&t, "disk.list", json!({"root": root})).await.unwrap();
    assert!(names(&top).contains(&"readme.md".to_string()));
}

#[cfg(unix)] // cfg-allow: 링크와 권한을 만들 수 있는 곳이 Unix 뿐이다
#[tokio::test]
async fn a_copied_folder_keeps_its_links_and_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let t = env().await;
    let outside = tempfile::tempdir().unwrap();
    tree(outside.path());
    let root = shared(&t, outside.path()).await;
    let at = |p: &str| Path::new(&root).join(p);
    std::os::unix::fs::symlink("app.ts", at("src/now.ts")).unwrap();
    std::fs::set_permissions(at("src"), std::fs::Permissions::from_mode(0o700)).unwrap();
    let copy = json!({"root": root, "paths": ["src"], "to_dir": "", "copy": true});
    rpc(&t, "disk.transfer", copy).await.unwrap();
    assert_eq!(
        std::fs::read_link(at("src 2/now.ts")).unwrap(),
        Path::new("app.ts")
    );
    let mode = std::fs::metadata(at("src 2")).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}
