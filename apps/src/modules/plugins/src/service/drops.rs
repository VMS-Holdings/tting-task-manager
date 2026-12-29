//! Finder 에서 플러그인 보기로 끈 파일: 셸이 플러그인 데이터 폴더 `drops/<id>/<이름>` 에 두고 경로를 화면에 넘긴다.

use tting_task_manager_platform::safe_name;

use super::*;

pub(crate) const DROPS_DIR: &str = "drops";

impl PluginService {
    /// 켜져 있고 `permissions.filesystem` 에 `data` 가 있는 바깥 플러그인인가.
    pub(super) async fn keeps_files(&self, id: &str) -> AppResult<bool> {
        let inst = self.instance(id).await.ok_or_else(|| not_running(id))?;
        Ok(!inst.builtin && inst.manifest.keeps_files())
    }

    /// 받을 파일 자리.
    pub async fn drop_target(&self, id: &str, name: &str) -> AppResult<Value> {
        if !self.keeps_files(id).await? {
            return Err(
                AppError::forbidden(format!("plugin {id}: files need filesystem data"))
                    .with_key("server.error.plugin_no_files", vars(&[("id", id)])),
            );
        }
        let dir = self
            .ctx
            .paths
            .plugin_data_dir(id)
            .join(DROPS_DIR)
            .join(tting_task_manager_base::ids::new_id().to_ascii_lowercase());
        std::fs::create_dir_all(&dir).map_err(AppError::internal)?;
        let path = dir.join(safe_name(name));
        Ok(json!({ "path": path }))
    }
}

#[cfg(test)]
mod tests {
    use super::safe_name;

    #[test]
    fn keeps_only_the_file_name() {
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name("C:\\a\\b.txt"), "b.txt");
        assert_eq!(safe_name("보고서 v2.pdf"), "보고서 v2.pdf");
        assert_eq!(safe_name(".."), "file");
        assert_eq!(safe_name("a\nb"), "a_b");
    }
}
