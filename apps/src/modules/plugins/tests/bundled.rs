//! 앱과 함께 나가는 플러그인: 모든 언어의 글 · 켜고 끄기 · 개발 폴더에 같은 것이 있을 때.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tting_task_manager_config::{Config, Paths};
use tting_task_manager_plugins::PluginService;
use tting_task_manager_plugins::registry::Remote;
use tting_task_manager_runtime::{Ctx, Stores};

fn read(p: &Path) -> Value {
    let text = std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

#[test]
fn bundled_apps_speak_every_language() {
    let apps = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let langs = read(&apps.join("locales/languages.json"))["required"].clone();
    // doc · sheet · slide 는 빌드하기 전 소스를 본다
    for id in [
        "bundled/calculator",
        "bundled/tsv",
        "bundled/notepad",
        "src/apps/bundled/doc",
        "src/apps/bundled/sheet",
        "src/apps/bundled/slide",
    ] {
        let dir = apps.join(id);
        let manifest = read(&dir.join("plugin.json"));
        let mut shown = vec![
            &manifest["name"],
            &manifest["description"],
            &manifest["menu"]["label"],
        ];
        let widgets = manifest["app"]["widgets"].as_array();
        shown.extend(widgets.into_iter().flatten().map(|w| &w["title"]));
        let en = read(&dir.join("locales/en.json"));
        for text in shown {
            let key = text.as_str().and_then(|s| s.strip_prefix("$t:"));
            assert!(key.is_some_and(|k| en[k].is_string()), "{id}: {text}");
        }
        for lang in langs.as_array().expect("required") {
            let lang = lang.as_str().expect("lang");
            let own = read(&dir.join(format!("locales/{lang}.json")));
            let keys = |v: &Value| -> Vec<String> {
                let mut k: Vec<String> = v.as_object().expect("messages").keys().cloned().collect();
                k.sort();
                k
            };
            assert_eq!(keys(&own), keys(&en), "{id}: {lang}");
        }
    }
}

fn put_app(dir: &Path, version: &str) {
    std::fs::create_dir_all(dir.join("ui")).unwrap();
    std::fs::write(dir.join("ui/index.html"), "<!doctype html>").unwrap();
    let m = json!({
        "id": "notepad", "version": version, "manifestVersion": 2, "name": "Notepad", "ui": "ui/index.html",
        "menu": {"section": "tools", "label": "Notepad"}, "app": {"icon": "pen-line", "files": ["txt"]}
    });
    std::fs::write(dir.join("plugin.json"), m.to_string()).unwrap();
}

fn service(paths: &Paths) -> std::sync::Arc<PluginService> {
    let ctx = Ctx::for_test(paths.clone(), Config::default(), Stores::default());
    PluginService::new(
        ctx,
        Remote::new("http://127.0.0.1:9", "http://127.0.0.1:9"),
        vec![],
    )
}

async fn only(svc: &PluginService) -> Value {
    let list = svc.list().await.unwrap();
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
    list["items"][0].clone()
}

#[tokio::test]
async fn a_bundled_app_stays_off_and_a_dev_folder_takes_its_place() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("bundled");
    put_app(&root.join("notepad"), "1.0.0");
    tting_task_manager_plugins::set_bundled_root(root);
    let paths = Paths::at(
        home.path().join("home"),
        tting_task_manager_testkit::repo_root(),
    );
    // 이 파일의 다른 값은 그대로 둔다
    std::fs::create_dir_all(paths.data_dir()).unwrap();
    let os = paths.data_dir().join("os.json");
    std::fs::write(&os, r#"{"disabled":["mail"],"welcome":false}"#).unwrap();

    let svc = service(&paths);
    svc.load_all().await;
    let p = only(&svc).await;
    assert_eq!(
        (&p["bundled"], &p["dev"], &p["enabled"], &p["active"]),
        (&json!(true), &json!(false), &json!(true), &json!(true))
    );
    assert_eq!(p["app"]["files"], json!(["txt"]));
    let refused = svc.install(None, "notepad", None, None).await.unwrap_err();
    assert_eq!(refused.key(), Some("server.error.plugin_builtin"));

    svc.toggle("notepad", false).await.unwrap();
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(&os).unwrap()).unwrap();
    assert_eq!(
        kept,
        json!({"disabled": ["mail", "plugin:notepad"], "welcome": false})
    );
    let again = service(&paths);
    again.load_all().await;
    let p = only(&again).await;
    assert_eq!(
        (&p["enabled"], &p["active"]),
        (&json!(false), &json!(false))
    );
    again.toggle("notepad", true).await.unwrap();
    assert_eq!(only(&again).await["active"], true);

    let mine = home.path().join("mine");
    put_app(&mine, "2.0.0");
    std::fs::create_dir_all(paths.plugins_dir()).unwrap();
    std::fs::write(
        paths.plugins_dir().join("dev.json"),
        json!({"dirs": [mine]}).to_string(),
    )
    .unwrap();
    let dev = service(&paths);
    dev.load_all().await;
    let p = only(&dev).await;
    assert_eq!(
        (&p["version"], &p["bundled"], &p["dev"]),
        (&json!("2.0.0"), &json!(false), &json!(true))
    );
    std::fs::remove_file(paths.plugins_dir().join("dev.json")).unwrap();
    dev.watch_dev().await;
    let p = only(&dev).await;
    assert_eq!(
        (&p["version"], &p["bundled"], &p["active"]),
        (&json!("1.0.0"), &json!(true), &json!(true))
    );
}
