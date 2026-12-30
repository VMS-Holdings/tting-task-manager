//! 플러그인을 더 받는 곳: GitHub 저장소 등록 · 목록 받기, 고른 파일과 폴더에서 설치.

use tting_task_manager_config::PluginSource;

use super::*;
use crate::github::{NO_ACCESS, Reader};
use crate::outside::parse_address;
use crate::registry::Held;
use crate::shelf::{self, Shape, Shelf};
use crate::tree::{self, Scan};

const MAX_FILE: u64 = 500 * 1024 * 1024;

/// 등록한 저장소의 마지막 목록과, 그 뒤로 새로 받지 못한 까닭.
#[derive(Clone, Default)]
pub(super) struct Source {
    pub shelf: Option<Arc<Shelf>>,
    pub error: Option<Value>,
}

fn key(repo: &str) -> String {
    repo.to_ascii_lowercase()
}

fn gone(repo: &str) -> AppError {
    AppError::not_found(format!("{repo} is not a plugin source"))
        .with_key("server.error.plugin_source_gone", vars(&[("repo", repo)]))
}

/// 볼 수 없는 저장소일 때만 다음 계정으로 넘어간다. 끝에 로그인 없이 읽다 난 오류(한도 등)는 계정이 들은 까닭을 덮지 않는다.
fn next_account(last: &mut Option<AppError>, signed_in: bool, e: AppError) -> AppResult<()> {
    if e.key() != Some(NO_ACCESS) && (signed_in || last.is_none()) {
        return Err(e);
    }
    last.get_or_insert(e);
    Ok(())
}

impl PluginService {
    fn shape(&self) -> Shape<'_> {
        Shape {
            platform: &self.platform,
            web: &self.remote.download,
        }
    }

    /// 등록한 저장소들. 설정 파일을 손으로 고쳐 저장소 이름이 아닌 것이 들어 있으면 뺀다.
    fn listed(&self) -> Vec<PluginSource> {
        let mut all = self.ctx.config().plugins.sources;
        all.retain(|s| parse_address(&s.repo).is_some_and(|a| a.repo == s.repo));
        all
    }

    pub(super) fn is_listed(&self, repo: &str) -> bool {
        self.listed()
            .iter()
            .any(|s| s.repo.eq_ignore_ascii_case(repo))
    }

    /// `repo` 는 `listed` 가 걸렀거나 `parse_address` 가 읽은 이름이라 폴더 밖을 가리키지 않는다.
    fn source_home(&self, repo: &str) -> PathBuf {
        shelf::home(&self.ctx.paths.plugins_dir(), repo)
    }

    /// 저장소를 읽을 때 쓸 토큰들. 회사 SSO 에 묶인 저장소처럼 계정마다 보이는 것이 달라 차례로 해 본다.
    async fn github_tokens(&self) -> Vec<Option<String>> {
        let mut out = Vec::new();
        let accounts = self.ctx.config().accounts;
        for (name, _) in accounts.iter().filter(|(_, a)| a.source == "github") {
            match tting_task_manager_accounts::access_token(&self.ctx, name, None).await {
                Ok(t) => out.push(Some(t)),
                Err(e) => tracing::warn!(account = %name, error = %e, "no GitHub token"),
            }
        }
        out.extend(self.github_token().await.map(Some));
        out.push(None);
        out
    }

    /// 읽을 수 있는 계정이 나올 때까지 해 본다.
    async fn read_repo(&self, repo: &str, branch: Option<&str>) -> AppResult<Shelf> {
        let home = self.source_home(repo);
        std::fs::create_dir_all(&home).map_err(AppError::internal)?;
        let mut last = None;
        for token in self.github_tokens().await {
            let r = Reader {
                remote: &self.remote,
                repo,
                token: token.as_deref(),
            };
            match shelf::read(&r, branch, &home, &self.shape()).await {
                Ok(s) => return Ok(s),
                Err(e) => next_account(&mut last, token.is_some(), e)?,
            }
        }
        Err(last.unwrap_or_else(|| gone(repo)))
    }

    /// 등록한 저장소마다의 목록. 6시간이 지났거나 `refresh` 면 새로 받고, 받지 못하면 지난 목록을 쓴다.
    pub(super) async fn sources(&self, refresh: bool) -> Vec<(PluginSource, Source)> {
        let asked = Utc::now();
        let all = self.listed();
        if all.is_empty() {
            return vec![];
        }
        let _one = self.source_io.lock().await;
        futures::future::join_all(all.into_iter().map(|s| async move {
            let now = self.source_now(&s, refresh, asked).await;
            (s, now)
        }))
        .await
    }

    async fn source_now(&self, s: &PluginSource, refresh: bool, asked: DateTime<Utc>) -> Source {
        let k = key(&s.repo);
        let mut had = self.shelves.read().await.get(&k).cloned();
        if had.is_none()
            && let Some(kept) =
                shelf::kept(&s.repo, &self.source_home(&s.repo), &self.shape()).await
        {
            had = Some(Source {
                shelf: Some(Arc::new(kept)),
                error: None,
            });
        }
        let had = had.unwrap_or_default();
        let since = if refresh {
            asked
        } else {
            asked - chrono::Duration::hours(REGISTRY_TTL_H)
        };
        if had.shelf.as_ref().is_some_and(|c| c.read_at >= since) {
            return had;
        }
        let now = match self.read_repo(&s.repo, s.branch.as_deref()).await {
            Ok(new) => Source {
                shelf: Some(Arc::new(new)),
                error: None,
            },
            Err(e) => {
                tracing::warn!(repo = %s.repo, error = %e, "plugin source refresh failed");
                Source {
                    error: Some(json!(e.body())),
                    ..had
                }
            }
        };
        self.shelves.write().await.insert(k, now.clone());
        now
    }

    /// 플러그인이 온 곳의 목록. 파일에서 온 것과 등록을 지운 저장소는 볼 곳이 없다.
    pub(super) async fn registry_for(
        &self,
        from: Option<&Outside>,
        refresh: bool,
    ) -> AppResult<Arc<Registry>> {
        let repo = match from {
            None => return self.registry(refresh).await,
            Some(Outside::File(f)) => return Err(gone(f)),
            Some(Outside::Repo(r)) => r,
        };
        let (_, s) = self
            .sources(refresh)
            .await
            .into_iter()
            .find(|(s, _)| s.repo.eq_ignore_ascii_case(repo))
            .ok_or_else(|| gone(repo))?;
        match (s.shelf, s.error) {
            (Some(shelf), _) => Ok(shelf.reg.clone()),
            (None, _) => Err(
                AppError::unavailable(format!("{repo}: no list yet")).with_key(
                    "server.error.plugin_source_unreachable",
                    vars(&[("repo", repo)]),
                ),
            ),
        }
    }

    /// 이미 받아 둔 목록만 본다. 새로 받지 않는다.
    pub(super) async fn known(&self, from: Option<&Outside>) -> Option<Arc<Registry>> {
        match from {
            None => self.registry.read().await.as_ref().map(|c| c.reg.clone()),
            Some(Outside::File(_)) => None,
            Some(Outside::Repo(r)) => {
                if !self.is_listed(r) {
                    return None;
                }
                let all = self.shelves.read().await;
                Some(all.get(&key(r))?.shelf.as_ref()?.reg.clone())
            }
        }
    }

    pub async fn add_source(&self, address: &str) -> AppResult<Value> {
        let a = parse_address(address).ok_or_else(|| {
            AppError::invalid("not a GitHub repository address")
                .with_key("server.error.plugin_source_address", Default::default())
        })?;
        let _one = self.source_io.lock().await;
        if a.repo.eq_ignore_ascii_case(&self.repo()) || self.is_listed(&a.repo) {
            return Err(
                AppError::conflict(format!("{} is already a plugin source", a.repo)).with_key(
                    "server.error.plugin_source_exists",
                    vars(&[("repo", &a.repo)]),
                ),
            );
        }
        let added = self.first_read(&a.repo, a.branches()).await;
        let (branch, shelf) = match added {
            Ok(x) => x,
            Err(e) => {
                let _ = std::fs::remove_dir_all(self.source_home(&a.repo));
                return Err(e);
            }
        };
        let mut all = self.listed();
        all.push(PluginSource {
            repo: a.repo.clone(),
            branch,
        });
        self.save_sources(&all)?;
        self.shelves.write().await.insert(
            key(&a.repo),
            Source {
                shelf: Some(Arc::new(shelf)),
                error: None,
            },
        );
        self.changed();
        Ok(json!({"repo": a.repo}))
    }

    async fn first_read(
        &self,
        repo: &str,
        branches: Vec<Option<String>>,
    ) -> AppResult<(Option<String>, Shelf)> {
        let mut last = None;
        for b in branches {
            match self.read_repo(repo, b.as_deref()).await {
                Ok(s) if s.reg.plugins.is_empty() => {
                    let scan = Scan {
                        problems: s.problems,
                        ..Default::default()
                    };
                    return Err(tree::no_plugin(repo, &scan));
                }
                Ok(s) => return Ok((b, s)),
                Err(e) if e.key() == Some(NO_ACCESS) => last = Some(e),
                Err(e) => return Err(e),
            }
        }
        Err(last.unwrap_or_else(|| gone(repo)))
    }

    /// 등록만 지운다. 설치한 플러그인은 그대로 두고 새 버전을 더 찾지 않는다.
    pub async fn remove_source(&self, repo: &str) -> AppResult<Value> {
        let _one = self.source_io.lock().await;
        if !self.is_listed(repo) {
            return Err(gone(repo));
        }
        let mut all = self.listed();
        all.retain(|s| !s.repo.eq_ignore_ascii_case(repo));
        self.save_sources(&all)?;
        self.shelves.write().await.remove(&key(repo));
        let _ = std::fs::remove_dir_all(self.source_home(repo));
        let here = Outside::Repo(repo.to_string());
        for (id, st) in self.read_state() {
            if Outside::same(st.from.as_ref(), Some(&here)) {
                self.ctx.events.resolved(&update_subject(&id));
            }
        }
        self.changed();
        Ok(json!({"repo": repo, "removed": true}))
    }

    fn save_sources(&self, all: &[PluginSource]) -> AppResult<()> {
        let path = ["plugins", "sources"];
        let op = if all.is_empty() {
            EditOp::delete(&path)
        } else {
            EditOp::set(
                &path,
                serde_yaml::to_value(all).map_err(AppError::internal)?,
            )
        };
        tting_task_manager_config::edit_config_file(&self.ctx.paths, None, &[op])?;
        self.ctx.reload_config().map(drop)
    }

    /// 등록한 저장소의 묶음 하나를 `dir` 에 놓는다.
    pub(super) async fn fetch_held(
        &self,
        repo: &str,
        id: &str,
        asset: &Asset,
        held: &Held,
        dir: &Path,
    ) -> AppResult<()> {
        let release = match held {
            Held::Folder(folder) => {
                let _one = self.source_io.lock().await;
                let (folder, dir, id) = (folder.clone(), dir.to_path_buf(), id.to_string());
                return shelf::blocking(move || take_one(&folder, &id, &dir)).await;
            }
            Held::Release(n) => *n,
        };
        let mut last = None;
        for token in self.github_tokens().await {
            let r = Reader {
                remote: &self.remote,
                repo,
                token: token.as_deref(),
            };
            match r.asset(release).await {
                Ok(res) => {
                    let body = crate::bundle::receive(res, id, asset).await?;
                    let part = dir.with_extension("part");
                    let (dir, id) = (dir.to_path_buf(), id.to_string());
                    return shelf::blocking(move || {
                        let out =
                            tree::extract(&body, &part).and_then(|()| take_one(&part, &id, &dir));
                        let _ = std::fs::remove_dir_all(&part);
                        out
                    })
                    .await;
                }
                Err(e) => next_account(&mut last, token.is_some(), e)?,
            }
        }
        Err(last.unwrap_or_else(|| gone(repo)))
    }

    /// 고른 zip · tar.gz 파일이나 폴더에서 설치한다. 플러그인이 여럿이면 `id` 를 고르게 돌려준다.
    /// `consent` 가 있으면 동의할 때 본 그 내용을 설치한다: 그사이 파일이 바뀌어도 다시 읽지 않는다.
    pub async fn install_file(
        &self,
        path: &str,
        id: Option<&str>,
        consent: Option<&str>,
    ) -> AppResult<Value> {
        let path = PathBuf::from(path.trim());
        let name = path
            .file_name()
            .filter(|_| path.is_absolute())
            .map(|n| n.to_string_lossy().to_string())
            .ok_or_else(|| missing(&path))?;
        let from = Outside::File(name);
        if let (Some(id), Some(consent)) = (id, consent)
            && let Some(m) = self.staged_of(&from, id).await
            && m.consent_digest() == consent
        {
            return self.commit_file(&from, &m, consent).await;
        }
        let staging = self.ctx.paths.plugins_dir().join(".staging");
        let part = staging.join(format!("file-{}", ulid::Ulid::new()));
        let picked = self.pick_file(&path, &part, &from, id).await;
        let _ = std::fs::remove_dir_all(&part);
        picked
    }

    async fn pick_file(
        &self,
        path: &Path,
        part: &Path,
        from: &Outside,
        id: Option<&str>,
    ) -> AppResult<Value> {
        let (src, to) = (path.to_path_buf(), part.to_path_buf());
        let scan = shelf::blocking(move || open_file(&src, &to)).await?;
        let found = match id {
            Some(id) => scan.found.iter().find(|f| f.manifest.id == id),
            None if scan.found.len() == 1 => scan.found.first(),
            None if scan.found.is_empty() => None,
            None => return Ok(self.choices(&scan)),
        };
        let Some(found) = found else {
            return Err(tree::no_plugin(from.place(), &scan));
        };
        let m = &found.manifest;
        self.guard_installable(&m.id)?;
        self.guard_live(&m.id)?;
        self.guard_place(&m.id, Some(from))?;
        self.drop_picked().await;
        let dir = self.staging_dir(&m.id, &m.version);
        tree::take(found, &dir)?;
        let m = self
            .check_staged(Some(from), &m.id, &m.version, dir)
            .await?;
        Ok(self.consent_payload(Some(from), &m, &m.consent_digest()))
    }

    /// 앞서 골라 놓고 설치하지 않은 것을 버린다. 파일에서 온 것은 마지막에 고른 하나만 설치할 수 있다.
    async fn drop_picked(&self) {
        self.staged.lock().await.retain(|(from, ..), s| {
            let keep = !matches!(from, Some(Outside::File(_)));
            if !keep {
                let _ = std::fs::remove_dir_all(&s.dir);
            }
            keep
        });
    }

    fn choices(&self, scan: &Scan) -> Value {
        let st = self.read_state();
        let items: Vec<Value> = scan
            .found
            .iter()
            .map(|f| {
                let msgs = Messages::load(&f.dir, &self.lang());
                let m = &f.manifest;
                json!({
                    "id": m.id, "version": m.version,
                    "name": msgs.text(&m.name),
                    "description": m.description.as_deref().map(|d| msgs.text(d)),
                    "installed": st.get(&m.id).and_then(|s| s.version.clone()),
                })
            })
            .collect();
        json!({"status": "choose", "items": items})
    }

    async fn commit_file(&self, from: &Outside, m: &Manifest, consent: &str) -> AppResult<Value> {
        self.guard_place(&m.id, Some(from))?;
        let _one = self.updating.lock().await;
        let _g = self.ops.lock().await;
        // 같은 버전을 다시 고르면 켜져 있는 폴더를 바꾸게 된다. Windows 는 도는 실행 파일을 지우지 못한다.
        if self
            .read_state()
            .get(&m.id)
            .and_then(|s| s.version.as_deref())
            == Some(&m.version)
        {
            self.deactivate(&m.id).await;
        }
        self.commit_staged(Some(from), &m.id, &m.version).await?;
        self.switch_to(&m.id, &m.version, consent, Some(from)).await
    }
}

fn missing(path: &Path) -> AppError {
    let path = path.display().to_string();
    AppError::not_found(format!("no file or folder at {path}")).keyed(
        "server.error.plugin_file_missing",
        "path",
        path,
    )
}

/// 고른 것을 폴더로 보고 플러그인을 찾는다. 압축은 `part` 에 푼다.
fn open_file(path: &Path, part: &Path) -> AppResult<Scan> {
    let meta = std::fs::metadata(path).map_err(|_| missing(path))?;
    if meta.is_dir() {
        return tree::scan(path);
    }
    if meta.len() > MAX_FILE {
        return Err(AppError::invalid("file is too large")
            .with_key("server.error.plugin_files_too_large", Default::default()));
    }
    let body = std::fs::read(path).map_err(|_| missing(path))?;
    tree::extract(&body, part)?;
    tree::scan(part)
}

fn take_one(root: &Path, id: &str, dir: &Path) -> AppResult<()> {
    let scan = tree::scan(root)?;
    match scan.found.iter().find(|f| f.manifest.id == id) {
        Some(f) => tree::take(f, dir),
        None => Err(tree::no_plugin(id, &scan)),
    }
}
