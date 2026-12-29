//! 승인 카드에 보일 것: 무엇을 하려는지의 글과, 되돌리기 어려운지. 비밀값은 여기서 가린다.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value};
use tting_task_manager_scrub::scrub;

pub(super) const DETAIL_MAX: usize = 4000;
const NOTE_MAX: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Risk {
    Low,
    High,
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct Shown {
    pub detail: String,
    /// AI 가 적은 설명.
    pub note: Option<String>,
    /// 보이지 않은 부분이 있다: 길어서 잘랐거나 비밀값을 가렸다.
    pub truncated: bool,
    pub risk: Risk,
}

pub(super) fn shown(tool: &str, input: &Value, cwd: &Path) -> Shown {
    let mut rest = input.as_object().cloned().unwrap_or_default();
    let explains = matches!(tool, "Bash" | "PowerShell");
    let note = explains.then(|| taken(&mut rest, "description")).flatten();
    let note = note.filter(|n| !n.trim().is_empty());
    let mut text = main_part(tool, &mut rest);
    for (name, value) in &rest {
        let value = match value {
            Value::String(s) => s.clone(),
            v => v.to_string(),
        };
        let gap = if text.is_empty() { "" } else { "\n" };
        let _ = write!(text, "{gap}{name}: {value}");
    }
    let masked = scrub(&text);
    let detail = visible(&masked);
    let truncated = *masked != *text || detail.chars().count() > DETAIL_MAX;
    Shown {
        detail: detail.chars().take(DETAIL_MAX).collect(),
        note: note.map(|n| visible(&tting_task_manager_scrub::scrubbed_line(&n, NOTE_MAX))),
        truncated,
        risk: if !truncated && is_mild(tool, input, cwd) {
            Risk::Low
        } else {
            Risk::High
        },
    }
}

/// 글자열이 아닌 값은 그대로 남겨 나머지 칸으로 보인다.
fn taken(input: &mut Map<String, Value>, key: &str) -> Option<String> {
    let text = input.get(key)?.as_str()?.to_string();
    input.shift_remove(key);
    Some(text)
}

/// 도구가 하려는 일의 알맹이. 꺼낸 칸은 `input` 에서 빠지고, 남은 칸은 부르는 쪽이 모두 보인다.
fn main_part(tool: &str, input: &mut Map<String, Value>) -> String {
    let mut take = |key: &str| taken(input, key);
    let lines = |mark: &str, text: &str| -> String {
        let marked = text.lines().map(|l| format!("{mark} {l}"));
        marked.collect::<Vec<_>>().join("\n")
    };
    match tool {
        "Bash" | "PowerShell" => take("command").unwrap_or_default(),
        "Write" | "Edit" => {
            let mut text = take("file_path").unwrap_or_default();
            for (key, mark) in [("old_string", "-"), ("new_string", "+"), ("content", "+")] {
                if let Some(part) = take(key) {
                    let _ = write!(text, "\n{}", lines(mark, &part));
                }
            }
            text
        }
        _ => String::new(),
    }
}

/// 보이지 않거나 글의 방향을 뒤집는 글자는 코드로 보인다. 화면의 글과 실제로 하는 일이 달라 보이지 않게 한다.
fn visible(text: &str) -> String {
    let hidden = |c: char| match c {
        '\n' | '\t' => false,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' => {
            true
        }
        '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' => true,
        '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0e}' | '\u{feff}' => true,
        '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}' => true,
        c => c.is_control(),
    };
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if hidden(c) {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    out
}

/// 보통 파일을 읽기만 하거나, git 으로 되돌릴 수 있는 프로젝트 안의 보통 파일을 고친다. 모르는 도구는 모두 아니다.
fn is_mild(tool: &str, input: &Value, cwd: &Path) -> bool {
    let keys = ["file_path", "notebook_path", "path"];
    let path = keys.iter().find_map(|k| input[k].as_str()).map(Path::new);
    match tool {
        "Read" | "Glob" | "Grep" | "LS" | "NotebookRead" => {
            path.is_none_or(|p| is_plain_to_read(p, cwd))
        }
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => {
            path.is_some_and(|p| is_project_file(p, cwd))
        }
        _ => false,
    }
}

/// 점으로 시작하는 파일 · 폴더에는 키와 토큰이 많다.
fn is_plain(path: &Path) -> bool {
    path.components()
        .all(|c| !c.as_os_str().to_string_lossy().starts_with('.'))
}

fn is_plain_to_read(path: &Path, cwd: &Path) -> bool {
    let Ok(file) = std::fs::canonicalize(cwd.join(path)) else {
        return false;
    };
    let inside = std::fs::canonicalize(cwd).ok();
    let inside = inside.and_then(|c| file.strip_prefix(c).ok().map(Path::to_path_buf));
    is_plain(&inside.unwrap_or(file))
}

fn is_project_file(path: &Path, cwd: &Path) -> bool {
    let real = |p: &Path| std::fs::canonicalize(p).ok();
    let file = || -> Option<PathBuf> {
        // 가리키는 곳이 아직 없는 링크는 프로젝트 밖에 파일을 만들 수 있다
        if path.is_symlink() {
            return real(path);
        }
        real(path).or_else(|| Some(real(path.parent()?)?.join(path.file_name()?)))
    };
    let (Some(file), Some(cwd)) = (file(), real(cwd)) else {
        return false;
    };
    path.is_absolute()
        && file.strip_prefix(&cwd).is_ok_and(is_plain)
        && cwd.ancestors().any(|d| d.join(".git").exists())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn of(tool: &str, input: Value) -> Shown {
        shown(tool, &input, Path::new("/nowhere"))
    }

    #[test]
    fn a_command_is_shown_whole_with_every_other_field() {
        let s = of(
            "Bash",
            json!({"command": "npm test\nnpm run build", "description": "Runs tests", "dangerouslyDisableSandbox": true}),
        );
        assert_eq!(
            s.detail,
            "npm test\nnpm run build\ndangerouslyDisableSandbox: true"
        );
        assert_eq!(s.note.as_deref(), Some("Runs tests"));
        assert_eq!((s.risk, s.truncated), (Risk::High, false));

        let edit = of(
            "Edit",
            json!({"file_path": "/p/a.rs", "old_string": "a\nb", "new_string": "c", "replace_all": true}),
        );
        assert_eq!(edit.detail, "/p/a.rs\n- a\n- b\n+ c\nreplace_all: true");
        let mcp = of("mcp__x__send", json!({"to": "kim", "n": 1}));
        assert_eq!(
            (mcp.detail.as_str(), mcp.risk),
            ("to: kim\nn: 1", Risk::High)
        );
        let issue = of("mcp__x__create_issue", json!({"description": "본문"}));
        assert_eq!(
            (issue.detail.as_str(), issue.note),
            ("description: 본문", None)
        );
        assert_eq!(of("Odd", json!("x")).detail, "");
    }

    #[test]
    fn secrets_and_letters_that_hide_what_runs_do_not_pass() {
        let secret = "hunter2hunter2";
        let s = of(
            "Bash",
            json!({"command": format!("curl -H 'x' --password={secret} \u{202e}moc.\u{7}")}),
        );
        assert!(!s.detail.contains(secret), "{}", s.detail);
        assert!(s.detail.ends_with("\\u{202e}moc.\\u{7}"), "{}", s.detail);
        assert!(s.truncated, "가린 것이 있다고 알린다");

        let s = of("Grep", json!({"pattern": "// a\u{2028}b\u{200d}\u{3164}"}));
        assert_eq!(s.detail, "pattern: // a\\u{2028}b\\u{200d}\\u{3164}");
    }

    #[test]
    fn a_cut_text_is_never_mild() {
        let long = json!({"pattern": "가".repeat(DETAIL_MAX + 1)});
        let s = of("Grep", long);
        assert_eq!(s.detail.chars().count(), DETAIL_MAX);
        assert_eq!((s.risk, s.truncated), (Risk::High, true));
        assert_eq!(of("Grep", json!({"pattern": "a"})).risk, Risk::Low);
        let edge = |side: &str| format!("-----{side} PRIVATE KEY-----");
        let masked = json!({"pattern": format!("{}\nrun()\n{}", edge("BEGIN"), edge("END"))});
        assert_eq!(of("Grep", masked).risk, Risk::High);
    }

    #[test]
    fn reading_is_mild_unless_the_place_holds_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let (home, project) = (tmp.path().join("h"), tmp.path().join("h/.work/p"));
        for d in [home.join(".ssh"), project.join(".aws")] {
            std::fs::create_dir_all(d).unwrap();
        }
        for f in [".ssh/id", ".work/p/a.md", ".work/p/.env", "notes.md"] {
            std::fs::write(home.join(f), "").unwrap();
        }
        let risk =
            |tool: &str, key: &str, path: PathBuf| shown(tool, &json!({key: path}), &project).risk;
        assert_eq!(risk("Read", "file_path", project.join("a.md")), Risk::Low);
        assert_eq!(risk("Read", "file_path", PathBuf::from("a.md")), Risk::Low);
        for high in [
            home.join(".ssh/id"),
            project.join(".env"),
            home.join("gone"),
        ] {
            assert_eq!(
                risk("Read", "file_path", high.clone()),
                Risk::High,
                "{high:?}"
            );
        }
        assert_eq!(risk("Grep", "path", home.join(".ssh")), Risk::High);
    }

    #[test]
    fn only_plain_files_of_a_git_project_are_mild_to_change() {
        let tmp = tempfile::tempdir().unwrap();
        let (project, outside) = (tmp.path().join("p"), tmp.path().join("o"));
        for d in [
            project.join("src"),
            project.join(".github"),
            outside.clone(),
        ] {
            std::fs::create_dir_all(d).unwrap();
        }
        let risk = |path: PathBuf| shown("Write", &json!({"file_path": path}), &project).risk;
        assert_eq!(risk(project.join("src/a.rs")), Risk::High, "git 이 없다");
        std::fs::create_dir(project.join(".git")).unwrap();
        assert_eq!(risk(project.join("src/a.rs")), Risk::Low);
        for high in [
            project.join(".git/hooks"),
            project.join(".github/ci.yml"),
            project.join(".env"),
            project.join("src/../../o/a"),
            project.join("gone/a.rs"),
            outside.join("a"),
            PathBuf::from("src/a.rs"),
        ] {
            assert_eq!(risk(high.clone()), Risk::High, "{high:?}");
        }
        let link = project.join("notes.md");
        // Windows 는 권한이 있어야 링크를 만든다
        if tting_task_manager_platform::symlink_file(&outside.join("not-yet"), &link).is_ok() {
            assert_eq!(risk(link), Risk::High, "가리키는 곳이 프로젝트 밖이다");
        }
    }
}
