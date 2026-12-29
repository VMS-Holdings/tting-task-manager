//! 플러그인이 자기 데이터 폴더에 만든 파일을 사용자의 다운로드 폴더에 복사한다.

use std::path::Component;

use tting_task_manager_platform::{safe_name, save_new};

use super::*;

/// 데이터 폴더 안의 보통 파일. 링크로 밖을 가리키면 `None`.
fn inside(root: &Path, file: &str) -> Option<PathBuf> {
    let rel = Path::new(file);
    let plain = |c: Component| matches!(c, Component::Normal(_) | Component::CurDir);
    if !rel.components().all(plain) {
        return None;
    }
    let root = std::fs::canonicalize(root).ok()?;
    let real = std::fs::canonicalize(root.join(rel)).ok()?;
    (real.starts_with(&root) && real.is_file()).then_some(real)
}

impl PluginService {
    pub(super) fn downloads(&self) -> PathBuf {
        tting_task_manager_platform::downloads_dir()
            .unwrap_or_else(|| self.ctx.paths.data_dir().join("exports"))
    }

    pub async fn save_file(&self, id: &str, file: &str) -> AppResult<Value> {
        self.save_file_to(id, file, self.downloads()).await
    }

    /// 도구의 답에 `files` 가 있으면 저장하고, 저장된 자리를 `result.saved_files` 에 적는다.
    pub async fn hand_over(&self, id: &str, answer: &mut Value, dir: PathBuf) -> AppResult<()> {
        let Some(files) = answer["files"].as_array().filter(|f| !f.is_empty()) else {
            return Ok(());
        };
        let mut saved = vec![];
        for f in files {
            let file = f.as_str().unwrap_or_default();
            saved.push(self.save_file_to(id, file, dir.clone()).await?["path"].take());
        }
        let result = answer["result"].take();
        answer["result"] = match result {
            Value::Object(_) | Value::Null => result,
            other => json!({ "result": other }),
        };
        answer["result"]["saved_files"] = json!(saved);
        Ok(())
    }

    pub async fn save_file_to(&self, id: &str, file: &str, dir: PathBuf) -> AppResult<Value> {
        if !self.keeps_files(id).await? {
            return Err(
                AppError::forbidden(format!("plugin {id}: saving needs filesystem data"))
                    .with_key("server.error.plugin_no_save", vars(&[("id", id)])),
            );
        }
        let from = inside(&self.ctx.paths.plugin_data_dir(id), file).ok_or_else(|| {
            AppError::not_found(format!("plugin {id}: no such file in its data folder"))
                .with_key("server.error.plugin_save_missing", vars(&[("id", id)]))
        })?;
        let name = safe_name(file);
        let to =
            tokio::task::spawn_blocking(move || save_new(std::fs::File::open(from)?, &dir, &name))
                .await
                .map_err(AppError::internal)?
                .map_err(AppError::internal)?;
        let name = to.file_name().map(|n| n.to_string_lossy().to_string());
        Ok(json!({ "path": to, "name": name }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_files_inside_the_folder() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("own");
        std::fs::create_dir_all(root.join("tmp")).unwrap();
        std::fs::write(root.join("tmp/a.csv"), "a").unwrap();
        let outside = d.path().join("secret.txt");
        std::fs::write(&outside, "s").unwrap();
        assert!(inside(&root, "tmp/a.csv").is_some());
        assert!(inside(&root, "./tmp/a.csv").is_some());
        let absolute = outside.to_string_lossy().to_string();
        for bad in [
            "../secret.txt",
            "tmp/../../secret.txt",
            "tmp/../tmp/a.csv",
            absolute.as_str(),
            "tmp",
            "",
            "tmp/none.csv",
        ] {
            assert_eq!(inside(&root, bad), None, "{bad}");
        }
    }
}
