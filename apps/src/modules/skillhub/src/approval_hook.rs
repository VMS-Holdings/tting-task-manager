//! Claude Code 의 승인 hook: 터미널에서 띄운 Claude Code 가 물을 때 `tting-task-manager approval-hook claude` 를 부르게 `settings.json` 에 적는다.
//! 남이 넣은 hook 과 다른 칸은 그대로 둔다.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value, json};
use tting_task_manager_base::AppResult;

use crate::setup::{edit_json, entry};

pub const COMMAND: &str = "approval-hook";
const AGENT: &str = "claude";
const FILE: &str = "settings.json";
const ASK: &str = "PermissionRequest";
/// 앱 서버가 폰의 답을 기다리는 시간. Claude Code 가 hook 을 끊기 전에 먼저 끝난다.
pub const WAIT: Duration = Duration::from_secs(55 * 60);
const ASK_SECS: u64 = WAIT.as_secs() + 5 * 60;
const SETTLE_SECS: u64 = 10;
/// 터미널에서 먼저 답했거나 더 기다릴 것이 없어진 사건.
const SETTLED: [&str; 5] = [
    "PostToolUse",
    "PostToolUseFailure",
    "Stop",
    "UserPromptSubmit",
    "SessionEnd",
];

/// 앱 서버와 같은 폴더에 놓이는 명령줄 도구.
pub fn cli() -> PathBuf {
    crate::beside_me(crate::CLI_BIN)
}

fn hook(cli: &Path, event: &str) -> Value {
    let (command, args) = tting_task_manager_platform::hook_command(cli, &[COMMAND, AGENT]);
    let mut h = json!({ "type": "command", "command": command });
    if let Some(args) = args {
        h["args"] = json!(args);
    }
    if event == ASK {
        h["timeout"] = json!(ASK_SECS);
    } else {
        h["timeout"] = json!(SETTLE_SECS);
        h["async"] = json!(true);
    }
    h
}

fn is_ours(h: &Value) -> bool {
    crate::calls_us(h, &[COMMAND, AGENT])
}

fn take_out(hooks: &mut Map<String, Value>) {
    hooks.retain(|_, groups| {
        let Some(groups) = groups.as_array_mut() else {
            return true;
        };
        let before = groups.len();
        groups.retain_mut(|g| {
            let Some(list) = g["hooks"].as_array_mut() else {
                return true;
            };
            let had = list.len();
            list.retain(|h| !is_ours(h));
            !(list.is_empty() && had > 0)
        });
        !(groups.is_empty() && before > 0)
    });
}

/// `cli` 가 있으면 넣고(전에 넣은 것은 바꾸고) 없으면 뺀다. 파일이 읽을 수 없는 모양이면 건드리지 않는다.
pub fn set(claude_dir: &Path, cli: Option<&Path>) -> AppResult<()> {
    let file = claude_dir.join(FILE);
    if cli.is_none() && !file.exists() {
        return Ok(());
    }
    edit_json(AGENT, &file, |root| {
        let had = root.get("hooks").is_some();
        let hooks = entry(root, "hooks", json!({}));
        let hooks = hooks.as_object_mut().ok_or("hooks")?;
        take_out(hooks);
        if let Some(cli) = cli {
            for event in [ASK].into_iter().chain(SETTLED) {
                let groups = hooks.entry(event).or_insert_with(|| json!([]));
                let groups = groups.as_array_mut().ok_or(event)?;
                groups.push(json!({ "hooks": [hook(cli, event)] }));
            }
        }
        if hooks.is_empty() && had {
            root.as_object_mut().ok_or("root")?.shift_remove("hooks");
        }
        Ok(())
    })
}

/// 지금 명령줄 도구를 부르는 hook 이 모두 들어 있는가.
pub fn is_current(claude_dir: &Path, cli: &Path) -> bool {
    let root = std::fs::read_to_string(claude_dir.join(FILE))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .unwrap_or_default();
    [ASK].into_iter().chain(SETTLED).all(|event| {
        let want = hook(cli, event);
        let groups = root["hooks"][event].as_array();
        let all = groups.into_iter().flatten();
        let mut ours = all.flat_map(|g| g["hooks"].as_array().into_iter().flatten());
        ours.any(|h| *h == want)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(dir: &str) -> PathBuf {
        Path::new(dir).join(crate::CLI_BIN)
    }

    fn read(dir: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(dir.join(FILE)).unwrap()).unwrap()
    }

    #[test]
    fn it_goes_in_and_out_without_touching_what_others_wrote() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let theirs = json!({
            "model": "opus",
            "hooks": {
                "PermissionRequest": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "theirs" }] }],
                "PreToolUse": [{ "matcher": "*", "hooks": [] }]
            },
            "zeta": 1
        });
        std::fs::write(dir.join(FILE), theirs.to_string()).unwrap();
        let (old, new) = (&at("/old"), &at("/new"));
        set(dir, Some(old)).unwrap();
        assert!(is_current(dir, old) && !is_current(dir, new));
        set(dir, Some(new)).unwrap();
        assert!(is_current(dir, new) && !is_current(dir, old));

        let on = read(dir);
        let asks = on["hooks"][ASK].as_array().unwrap();
        assert_eq!(asks.len(), 2, "전에 넣은 것을 바꾸고 겹쳐 넣지 않는다");
        assert_eq!(asks[0], theirs["hooks"][ASK][0]);
        assert_eq!(asks[1]["hooks"][0]["timeout"], ASK_SECS);
        assert!(asks[1]["hooks"][0].get("async").is_none());
        for event in SETTLED {
            assert_eq!(on["hooks"][event][0]["hooks"][0]["async"], true, "{event}");
        }

        set(dir, None).unwrap();
        assert_eq!(read(dir), theirs);
        let keys: Vec<_> = read(dir).as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["model", "hooks", "zeta"]);
    }

    #[test]
    fn the_same_hook_of_tting_os_is_left_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let other = Path::new("/Applications/tting-os.app/Contents/MacOS/tting-os");
        let theirs = json!({ "hooks": { ASK: [{ "hooks": [hook(other, ASK)] }] } });
        std::fs::write(dir.join(FILE), theirs.to_string()).unwrap();
        set(dir, Some(&at("/a"))).unwrap();
        assert_eq!(read(dir)["hooks"][ASK].as_array().unwrap().len(), 2);
        assert!(is_current(dir, &at("/a")));
        set(dir, None).unwrap();
        assert_eq!(read(dir), theirs);
    }

    #[test]
    fn a_missing_file_is_made_and_an_odd_one_is_left_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".claude");
        set(&dir, None).unwrap();
        assert!(!dir.exists());
        set(&dir, Some(&at("/a"))).unwrap();
        set(&dir, None).unwrap();
        assert_eq!(read(&dir), json!({}));
        for odd in ["{ // note\n}", "[]", r#"{"hooks": []}"#] {
            std::fs::write(dir.join(FILE), odd).unwrap();
            assert!(set(&dir, Some(&at("/a"))).is_err(), "{odd}");
            assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), odd);
        }
    }
}
