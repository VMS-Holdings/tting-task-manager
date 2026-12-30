//! 새 버전 확인과 알림, 자동 업데이트, 버전마다의 변경 사항 (`plugins.changes`).

use super::*;
use crate::apps::Lack;

/// 변경 사항 하나가 화면으로 나가는 길이.
const NOTES_MAX_CHARS: usize = 8000;

pub(super) fn update_subject(id: &str) -> String {
    format!("plugin_update:{id}")
}

fn changes_of(id: &str) -> Value {
    json!({"screen": "plugins", "key": id, "tab": "changes"})
}

/// 새 버전 `ver` 를 앱이 스스로 올리는가 (`auto`), 권한 확인을 기다리는가 (`consent`).
pub(super) fn plan(auto: bool, st: &PluginState, ver: &str) -> Option<&'static str> {
    if !auto || !st.enabled {
        return None;
    }
    if st.held.as_deref() != Some(ver) {
        return Some("auto");
    }
    st.update_error.is_none().then_some("consent")
}

impl PluginService {
    /// 이 컴퓨터와 앱에서 받을 수 있는 더 새 버전. 개발 폴더로 연 것과 배포가 끝난 것에는 없다.
    pub(super) fn newer_version(
        &self,
        reg: &Registry,
        id: &str,
        st: &PluginState,
    ) -> Option<String> {
        if state::dev_dir(&self.ctx.paths, id).is_some() || crate::superseded(id) {
            return None;
        }
        let (v, _) = self.pick(self.find(reg, id).ok()?, None).ok()?;
        registry::newer(&v.version, st.version.as_deref()?).then(|| v.version.clone())
    }

    /// 목록을 새로 받는다. 자동 업데이트를 껐으면 새 버전을 알린다.
    pub async fn check_updates(&self) -> AppResult<()> {
        let (official, _) = tokio::join!(self.registry(true), self.sources(true));
        self.tell_updates().await;
        official.map(drop)
    }

    /// 새 버전을 받아 두고, 플러그인이 `quiet` 동안 쉬었으면 바꾼다. 사람이 정할 버전(`held`)은 두고 간다.
    pub async fn auto_update(&self, quiet: Duration) {
        if !self.ctx.config().plugins.auto_update {
            return;
        }
        for id in self.read_state().into_keys() {
            let _one = self.updating.lock().await;
            let Some(st) = self.read_state().remove(&id) else {
                continue;
            };
            let Some(reg) = self.known(st.from.as_ref()).await else {
                continue;
            };
            let Some(ver) = self.newer_version(&reg, &id, &st) else {
                continue;
            };
            let target = (st.from.clone(), id, ver);
            if !st.enabled
                || st.held.as_ref() == Some(&target.2)
                || self
                    .missed
                    .lock()
                    .expect("missed updates")
                    .contains(&target)
            {
                continue;
            }
            let (_, id, ver) = &target;
            match self.update_from(&reg, id, &st, None, Some(quiet)).await {
                Ok(v) if v["status"] == "installed" => {
                    self.ctx.events.notice(
                        NoticeLevel::Info,
                        "plugins.notice_updated",
                        self.named(&reg, id, ver),
                        Some(changes_of(id)),
                    );
                }
                Ok(v) if v["status"] == "consent_required" => self.hold(&reg, id, ver),
                Ok(_) if st.update_error.is_some() => {
                    self.write_state(id, |s| s.update_error = None);
                    self.changed();
                }
                Ok(_) => {}
                Err(e) => {
                    tracing::warn!(plugin = %id, version = %ver, error = %e, "plugin auto update failed");
                    let why = json!(e);
                    self.write_state(id, |s| s.update_error = Some(why));
                    self.missed.lock().expect("missed updates").insert(target);
                    self.changed();
                }
            }
        }
    }

    fn hold(&self, reg: &Registry, id: &str, ver: &str) {
        let wrote = self.write_state(id, |s| {
            s.held = Some(ver.to_string());
            s.told = Some(ver.to_string());
            s.update_error = None;
        });
        if wrote {
            self.tell(
                reg,
                id,
                ver,
                NoticeLevel::Warn,
                "plugins.notice_needs_consent",
            );
            self.changed();
        }
    }

    /// 그사이 지운 플러그인의 상태는 다시 만들지 않는다.
    pub(super) fn write_state(&self, id: &str, f: impl FnOnce(&mut PluginState)) -> bool {
        self.read_state().contains_key(id)
            && self
                .update_state(id, f)
                .inspect_err(
                    |e| tracing::warn!(plugin = %id, error = %e, "plugin state write failed"),
                )
                .is_ok()
    }

    /// 사람을 기다리는 새 버전의 알림. 업데이트하거나 지우면 읽음이 된다.
    fn tell(&self, reg: &Registry, id: &str, ver: &str, level: NoticeLevel, key: &str) {
        let subject = update_subject(id);
        self.ctx.events.resolved(&subject);
        self.ctx.events.notice_about(
            &subject,
            level,
            key,
            self.named(reg, id, ver),
            Some(changes_of(id)),
        );
    }

    fn named(&self, reg: &Registry, id: &str, ver: &str) -> Value {
        let name = reg
            .plugins
            .iter()
            .find(|p| p.id == id)
            .map(|p| registry::localized(&p.name, &self.lang(), id));
        json!({"name": name, "version": ver})
    }

    pub(super) async fn tell_updates(&self) {
        self.missed.lock().expect("missed updates").clear();
        let auto = self.ctx.config().plugins.auto_update;
        for (id, st) in self.read_state() {
            let Some(reg) = self.known(st.from.as_ref()).await else {
                continue;
            };
            let subject = update_subject(&id);
            let Some(ver) = self.newer_version(&reg, &id, &st) else {
                self.ctx.events.resolved(&subject);
                continue;
            };
            if auto || !st.enabled || st.told.as_ref() == Some(&ver) {
                continue;
            }
            let wrote = self.write_state(&id, |s| {
                s.told = Some(ver.clone());
                s.update_error = None;
            });
            if wrote {
                self.tell(&reg, &id, &ver, NoticeLevel::Info, "plugins.notice_update");
            }
        }
    }

    /// 버전마다의 변경 사항, 새것부터. `new` 는 지금 업데이트하면 들어오는 버전이다.
    pub async fn changes(&self, id: &str) -> AppResult<Value> {
        let st = self.read_state().remove(id).unwrap_or_default();
        let from = st.from.as_ref();
        let kept = match from {
            None => true,
            Some(Outside::Repo(r)) => self.is_listed(r),
            Some(Outside::File(_)) => false,
        };
        if !kept {
            return Ok(json!({"items": []}));
        }
        let reg = self.registry_for(from, false).await?;
        let Some(p) = reg.plugins.iter().find(|p| p.id == id) else {
            return Ok(json!({"items": []}));
        };
        let target = self.newer_version(&reg, id, &st);
        let installed = st.version.as_deref();
        let mut versions: Vec<_> = p
            .versions
            .iter()
            .filter(|v| {
                v.assets.contains_key(&self.platform) || v.assets.contains_key(registry::ANY)
            })
            .collect();
        versions.sort_by_key(|v| std::cmp::Reverse(registry::parse_ver(&v.version)));
        let items: Vec<Value> = versions
            .into_iter()
            .map(|v| {
                let coming = target.as_deref().is_some_and(|t| {
                    !registry::newer(&v.version, t)
                        && installed.is_some_and(|cur| registry::newer(&v.version, cur))
                });
                let lack = self.host().lacks(&v.apps, v.min_app_version.as_deref());
                let other_app = lack == Some(Lack::App);
                let needs_app = lack.and_then(|l| match l {
                    Lack::Version(v) => Some(v),
                    Lack::App => None,
                });
                json!({
                    "version": v.version,
                    "released_at": v.released_at,
                    "notes": v.notes.as_deref().map(|n| n.chars().take(NOTES_MAX_CHARS).collect::<String>()),
                    "url": v.page.clone().unwrap_or_else(|| self.remote.release_page(&reg.repo, &format!("{id}-v{}", v.version))),
                    "installed": installed == Some(v.version.as_str()),
                    "new": coming,
                    "needs_app": needs_app,
                    "other_app": other_app,
                })
            })
            .collect();
        Ok(json!({"items": items}))
    }
}
