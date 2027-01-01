//! 레지스트리 받기 · 검증 · 카탈로그.

use super::*;
use crate::apps::{Host, Lack, OWN};
use crate::registry::Signed;

impl PluginService {
    pub(super) async fn cache_load(&self, repo: &str) -> Option<Signed> {
        let db = self.ctx.app_sqlite().ok()?;
        crate::db::get(db, repo).await.unwrap_or_else(|e| {
            tracing::warn!(error = %e, "plugin registry cache read failed");
            None
        })
    }

    pub(super) async fn cache_store(&self, repo: &str, serial: u64, s: &Signed) {
        let Ok(db) = self.ctx.app_sqlite() else {
            return;
        };
        if let Err(e) = crate::db::put(db, repo, serial, s).await {
            tracing::warn!(error = %e, "plugin registry cache write failed");
        }
    }

    pub(super) async fn github_token(&self) -> Option<String> {
        let r = self.ctx.config().plugins.github_token_secret_ref?;
        let key = SecretKey::parse(&r).ok()?;
        let v = self.ctx.secrets.get(&key).await.ok()??;
        Some(v.expose().to_string())
    }

    pub(super) fn keys(&self) -> Vec<&str> {
        self.keys.iter().map(String::as_str).collect()
    }

    /// 마지막 레지스트리 오류 (doctor 가 본다).
    pub fn registry_error(&self) -> Option<String> {
        self.registry_error.read().expect("err").clone()
    }

    /// 검증된 레지스트리. 6시간 캐시. 받기 · 검증이 실패하면 이전 캐시를 쓴다.
    pub async fn registry(&self, refresh: bool) -> AppResult<Arc<Registry>> {
        let repo = self.repo();
        if self.registry.read().await.is_none()
            && let Some(s) = self.cache_load(&repo).await
            && let Ok(reg) = registry::verify(&s, &self.keys(), &repo, None)
        {
            *self.registry.write().await = Some(CachedRegistry {
                reg: Arc::new(reg),
                fetched_at: DateTime::<Utc>::MIN_UTC,
            });
        }
        if !refresh
            && let Some(c) = self.registry.read().await.as_ref()
            && Utc::now() - c.fetched_at < chrono::Duration::hours(REGISTRY_TTL_H)
            && c.reg.repo.eq_ignore_ascii_case(&repo)
        {
            return Ok(c.reg.clone());
        }
        let floor = self
            .registry
            .read()
            .await
            .as_ref()
            .filter(|c| c.reg.repo.eq_ignore_ascii_case(&repo))
            .map(|c| c.reg.serial);
        let token = self.github_token().await;
        let fetched = async {
            let s = self.remote.fetch(&repo, token.as_deref()).await?;
            let reg = registry::verify(&s, &self.keys(), &repo, floor)?;
            Ok::<_, AppError>((s, reg))
        }
        .await;
        match fetched {
            Ok((s, reg)) => {
                self.cache_store(&repo, reg.serial, &s).await;
                let reg = Arc::new(reg);
                *self.registry.write().await = Some(CachedRegistry {
                    reg: reg.clone(),
                    fetched_at: Utc::now(),
                });
                *self.registry_error.write().expect("err") = None;
                self.apply_delisted(&reg).await;
                Ok(reg)
            }
            Err(e) => {
                tracing::warn!(error = %e, "plugin registry refresh failed");
                *self.registry_error.write().expect("err") = Some(e.to_string());
                match self.registry.read().await.as_ref() {
                    Some(c) if c.reg.repo.eq_ignore_ascii_case(&repo) => Ok(c.reg.clone()),
                    _ => Err(e),
                }
            }
        }
    }

    /// 설치된 플러그인이 레지스트리에서 빠졌으면 표시하고, 사유가 `security` 면 끈다.
    pub(super) async fn apply_delisted(&self, reg: &Registry) {
        for (id, st) in self.read_state() {
            if st.from.is_some() {
                continue;
            }
            let reason = reg
                .delisted
                .iter()
                .find(|d| d.id == id)
                .map(|d| d.reason.clone())
                .or_else(|| {
                    (!reg.plugins.iter().any(|p| p.id == id)).then(|| "missing".to_string())
                });
            if reason == st.delisted {
                continue;
            }
            let security = reason.as_deref() == Some("security");
            if security {
                self.deactivate(&id).await;
                self.notice(
                    NoticeLevel::Error,
                    "plugins.notice_security_off",
                    json!({"id": id}),
                    "plugins",
                    &id,
                );
            }
            if let Err(e) = self.update_state(&id, |s| {
                s.delisted = reason.clone();
                if security {
                    s.enabled = false;
                }
            }) {
                tracing::warn!(plugin = %id, error = %e, "plugin state write failed");
            }
        }
        self.changed();
    }

    pub(super) fn beta(&self) -> bool {
        self.ctx.config().plugins.channel == "beta"
    }

    pub(super) fn find<'a>(&self, reg: &'a Registry, id: &str) -> AppResult<&'a RegPlugin> {
        if reg.delisted.iter().any(|d| d.id == id) {
            return Err(delisted(id));
        }
        reg.plugins
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| not_in_registry(id))
    }

    pub(super) fn pick<'a>(
        &self,
        p: &'a RegPlugin,
        want: Option<&str>,
    ) -> AppResult<(&'a registry::RegVersion, &'a Asset)> {
        let app = Some(self.host());
        registry::pick(p, &self.platform, app, self.beta(), want).ok_or_else(|| {
            match self.lacks(p, want) {
                Some(why) => unfit(&p.id, why),
                None => no_asset(&p.id, &self.platform),
            }
        })
    }

    pub(super) fn host(&self) -> Host<'_> {
        Host(self.app_version.as_deref())
    }

    /// 앱 때문에만 못 까는 판이면 그 까닭.
    fn lacks(&self, p: &RegPlugin, want: Option<&str>) -> Option<Lack> {
        let (v, _) = registry::pick(p, &self.platform, None, self.beta(), want)?;
        self.host().lacks(&v.apps, v.min_app_version.as_deref())
    }

    /// 공식 저장소와 등록한 저장소의 플러그인 + 설치 상태 (`plugins.catalog`).
    pub async fn catalog(&self, refresh: bool) -> AppResult<Value> {
        let (official, sources) = tokio::join!(self.registry(refresh), self.sources(refresh));
        if refresh {
            self.tell_updates().await;
        }
        let mut items = Vec::new();
        let mut places = Vec::new();
        let registry = match &official {
            Ok(reg) => {
                items.extend(self.catalog_items(None, reg));
                let at = self.registry.read().await.as_ref().map(|c| c.fetched_at);
                json!({
                    "repo": reg.repo, "serial": reg.serial, "generated_at": reg.generated_at,
                    "fetched_at": at.filter(|t| *t != DateTime::<Utc>::MIN_UTC),
                    "stale": self.registry_error(),
                    "platform": self.platform,
                })
            }
            Err(e) => json!({ "repo": self.repo(), "error": e.body() }),
        };
        for (source, now) in &sources {
            let shelf = now.shelf.as_ref();
            if let Some(shelf) = shelf {
                let from = Outside::Repo(source.repo.clone());
                items.extend(self.catalog_items(Some(&from), &shelf.reg));
            }
            places.push(json!({
                "repo": source.repo, "branch": source.branch,
                "private": shelf.is_some_and(|s| s.private),
                "read_at": shelf.map(|s| s.read_at).filter(|t| *t != DateTime::<Utc>::MIN_UTC),
                "problems": shelf.map(|s| s.problems.clone()).unwrap_or_default(),
                "error": now.error,
            }));
        }
        let delisted = official.map(|r| r.delisted.clone()).unwrap_or_default();
        Ok(json!({ "items": items, "delisted": delisted, "registry": registry, "sources": places }))
    }

    fn catalog_items(&self, from: Option<&Outside>, reg: &Registry) -> Vec<Value> {
        let lang = self.lang();
        let st = self.read_state();
        reg.plugins
            .iter()
            .filter(|p| !crate::superseded(&p.id))
            .filter(|p| p.channel != "beta" || self.beta())
            .map(|p| {
                let best = registry::pick(p, &self.platform, Some(self.host()), self.beta(), None);
                let lack = best.is_none().then(|| self.lacks(p, None)).flatten();
                let unavailable = best.is_none().then_some(match &lack {
                    Some(Lack::App) => "other_app",
                    Some(Lack::Version(_)) => "app_version",
                    None if p.versions.is_empty() => "no_build",
                    None => "platform",
                });
                let needs_app = lack.and_then(|l| match l {
                    Lack::Version(v) => Some(v),
                    Lack::App => None,
                });
                let newest = p
                    .versions
                    .iter()
                    .max_by_key(|v| registry::parse_ver(&v.version));
                let platforms: Vec<&String> = newest
                    .map(|v| v.assets.keys().collect())
                    .unwrap_or_default();
                let apps =
                    newest.map(|v| crate::apps::names(&v.apps, v.min_app_version.as_deref()));
                let installed = st
                    .get(&p.id)
                    .filter(|s| Outside::same(s.from.as_ref(), from));
                json!({
                    "id": p.id,
                    "from": from,
                    "name": registry::localized(&p.name, &lang, &p.id),
                    "description": registry::localized(&p.description, &lang, ""),
                    "category": crate::manifest::known_category(p.shelf.clone()),
                    "tile": p.tile,
                    "headline": (!p.headline.is_empty()).then(|| registry::localized(&p.headline, &lang, "")),
                    "publisher": p.publisher,
                    "channel": p.channel,
                    "latest": best.map(|(v, _)| v.version.clone()),
                    "size": best.map(|(_, a)| a.size),
                    "available": best.is_some(),
                    "unavailable": unavailable,
                    "min_app_version": needs_app,
                    "platforms": platforms,
                    "apps": apps.unwrap_or_default(),
                    "about": p.about.is_some(),
                    "short": p.about.as_ref().is_some_and(|a| !a.shorts.is_empty()),
                    "installed": installed.and_then(|s| s.version.clone()),
                })
            })
            .collect()
    }
}

pub(super) fn unfit(id: &str, why: Lack) -> AppError {
    match why {
        Lack::Version(min) => AppError::not_found(format!("{id} needs app {min}")).with_key(
            "server.error.plugin_needs_app",
            vars(&[("id", id), ("version", &min)]),
        ),
        Lack::App => AppError::not_found(format!("{id} is not for {OWN}"))
            .with_key("server.error.plugin_other_app", vars(&[("id", id)])),
    }
}

pub(super) fn no_asset(id: &str, platform: &str) -> AppError {
    AppError::not_found(format!("{id} has no build for {platform}")).with_key(
        "server.error.plugin_no_asset",
        vars(&[("id", id), ("platform", platform)]),
    )
}
