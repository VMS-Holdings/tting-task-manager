//! 개발 중인 플러그인 폴더 지켜보기. 폴더를 더하고 빼는 것과 그 안의 파일이 바뀌는 것을 앱을 켜 둔 채 따라간다.

use super::*;

/// 띄우지 못한 폴더. 파일이 다시 바뀔 때까지 그대로 둔다
pub(super) struct Broken {
    id: String,
    mark: u64,
    error: String,
}

#[derive(Default)]
pub(super) struct DevWatch {
    /// 바뀐 것을 본 폴더와 그때의 표시. 빌드가 파일을 쓰는 중일 수 있어, 다음에 볼 때도 그대로면 다시 띄운다
    settling: std::sync::Mutex<HashMap<PathBuf, u64>>,
    broken: std::sync::Mutex<HashMap<PathBuf, Broken>>,
}

impl PluginService {
    pub(super) fn dev_error(&self, id: &str) -> Option<String> {
        let all = self.dev.broken.lock().expect("broken dev folders");
        all.values().find(|b| b.id == id).map(|b| b.error.clone())
    }

    pub(super) fn dev_failed(&self, dir: &Path, mark: u64, error: &AppError) {
        tracing::warn!(dir = %dir.display(), error = %error, "dev plugin failed");
        let id = state::read_manifest(dir).map(|m| m.id).unwrap_or_default();
        self.dev.broken.lock().expect("broken dev folders").insert(
            dir.to_path_buf(),
            Broken {
                id,
                mark,
                error: error.to_string(),
            },
        );
    }

    pub async fn watch_dev(&self) -> bool {
        let dirs = state::sideload_dirs(&self.ctx.paths);
        let mut changed = self.drop_detached(&dirs).await;
        for dir in dirs {
            let mark = state::mark(&dir);
            if !self.dev_is_new(&dir, mark).await {
                continue;
            }
            let _one = self.ops.lock().await;
            self.dev
                .broken
                .lock()
                .expect("broken dev folders")
                .remove(&dir);
            if let Err(e) = self.start(&dir, true).await {
                self.dev_failed(&dir, mark, &e);
            }
            changed = true;
        }
        if changed {
            self.changed();
        }
        changed
    }

    /// 뜬 것과 다르고, 지난번에 본 뒤로 더 바뀌지 않았는가.
    async fn dev_is_new(&self, dir: &Path, mark: u64) -> bool {
        let running = self.instances.read().await;
        let same = running.values().any(|i| i.dir == dir && i.mark == mark);
        drop(running);
        let mut settling = self.dev.settling.lock().expect("settling dev folders");
        let broken = self.dev.broken.lock().expect("broken dev folders");
        if same || broken.get(dir).is_some_and(|b| b.mark == mark) {
            settling.remove(dir);
            return false;
        }
        if settling.get(dir) == Some(&mark) {
            settling.remove(dir);
            return true;
        }
        settling.insert(dir.to_path_buf(), mark);
        false
    }

    /// 목록에서 빠진 폴더를 내리고, 앱과 함께 나가는 것이나 깔아 둔 것이 있으면 그것을 다시 띄운다.
    async fn drop_detached(&self, dirs: &[PathBuf]) -> bool {
        let bundled = state::bundled_dirs();
        self.dev
            .broken
            .lock()
            .expect("broken dev folders")
            .retain(|d, _| dirs.contains(d));
        let gone: Vec<String> = {
            let running = self.instances.read().await;
            let dev = running.iter().filter(|(_, i)| i.dev);
            dev.filter(|(_, i)| !dirs.contains(&i.dir) && !bundled.contains(&i.dir))
                .map(|(id, _)| id.clone())
                .collect()
        };
        for id in &gone {
            let _one = self.ops.lock().await;
            self.deactivate(id).await;
            let kept = match state::dev_dir(&self.ctx.paths, id) {
                Some((dir, _)) => (!state::is_off(&self.ctx.paths, id)).then_some((dir, true)),
                None => self
                    .read_state()
                    .remove(id)
                    .filter(|s| s.enabled)
                    .and_then(|s| Some((self.installed_dir(id, &s.version?), false))),
            };
            if let Some((dir, dev)) = kept
                && let Err(e) = self.start(&dir, dev).await
            {
                tracing::warn!(plugin = %id, error = %e, "the installed plugin did not come back");
            }
        }
        !gone.is_empty()
    }
}
