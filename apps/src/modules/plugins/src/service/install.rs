//! 설치 · 업데이트 · 롤백 · 지우기 · 켜고 끄기.

use super::catalog::{needs_app, no_asset};
use super::*;

fn stage_key(from: Option<&Outside>, id: &str, ver: &str) -> StageKey {
    (from.cloned(), id.to_string(), ver.to_string())
}

impl PluginService {
    /// 묶음을 받아 확인해 둔다. 이미 받아 둔 것이 있으면 그것을 쓴다.
    pub(super) async fn stage(
        &self,
        from: Option<&Outside>,
        id: &str,
        ver: &str,
        asset: &Asset,
    ) -> AppResult<Manifest> {
        if let Some(s) = self.staged.lock().await.get(&stage_key(from, id, ver))
            && s.dir.is_dir()
        {
            return Ok(s.manifest.clone());
        }
        let dir = self.staging_dir(id, ver);
        match (from, &asset.held) {
            (Some(Outside::Repo(repo)), Some(held)) => {
                self.fetch_held(repo, id, asset, held, &dir).await?;
            }
            _ => {
                self.remote.check_url(&self.repo(), &asset.url)?;
                let body = crate::bundle::download(&self.remote.http, id, asset).await?;
                crate::bundle::unpack(id, &body, &dir)?;
            }
        }
        self.check_staged(from, id, ver, dir).await
    }

    pub(super) fn staging_dir(&self, id: &str, ver: &str) -> PathBuf {
        self.ctx
            .paths
            .plugins_dir()
            .join(".staging")
            .join(format!("{id}-{ver}-{}", ulid::Ulid::new()))
    }

    /// `dir` 에 놓인 묶음이 부른 그 플러그인이고 이 컴퓨터에서 도는지 본다. 아니면 지운다.
    pub(super) async fn check_staged(
        &self,
        from: Option<&Outside>,
        id: &str,
        ver: &str,
        dir: PathBuf,
    ) -> AppResult<Manifest> {
        match state::read_manifest(&dir).and_then(|m| self.fits(m, id, ver, &dir)) {
            Ok(m) => {
                let manifest = m.clone();
                let old = self
                    .staged
                    .lock()
                    .await
                    .insert(stage_key(from, id, ver), Staged { dir, manifest });
                if let Some(old) = old {
                    let _ = std::fs::remove_dir_all(old.dir);
                }
                Ok(m)
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dir);
                Err(e)
            }
        }
    }

    fn fits(&self, m: Manifest, id: &str, ver: &str, dir: &Path) -> AppResult<Manifest> {
        let bad = |why: String| {
            AppError::invalid(why.clone()).with_key(
                "server.error.plugin_bundle_invalid",
                vars(&[("id", id), ("reason", &why)]),
            )
        };
        if m.id != id || m.version != ver {
            return Err(bad(format!("bundle is {}@{}", m.id, m.version)));
        }
        if let (Some(min), Some(app)) = (&m.min_app_version, &self.app_version)
            && registry::newer(min, app)
        {
            return Err(needs_app(id, min));
        }
        if !m.supports(&self.platform) {
            return Err(no_asset(id, &self.platform));
        }
        if let Some(s) = &m.server
            && !tting_task_manager_platform::plugin_bin(dir, &s.bin).is_file()
        {
            return Err(bad(format!("{} is missing", s.bin)));
        }
        Ok(m)
    }

    /// 받아 둔 것 가운데 그곳에서 온 그 플러그인.
    pub(super) async fn staged_of(&self, from: &Outside, id: &str) -> Option<Manifest> {
        let all = self.staged.lock().await;
        let of = |k: &StageKey| k.0.as_ref() == Some(from) && k.1 == id;
        let (_, s) = all.iter().find(|(k, s)| of(k) && s.dir.is_dir())?;
        Some(s.manifest.clone())
    }

    /// 등록한 저장소는 같은 버전의 내용을 바꿀 수 있다. 다시 물을 때는 지난번에 받은 것을 쓰지 않는다.
    async fn drop_staged(&self, from: Option<&Outside>, id: &str, ver: &str) {
        if let Some(s) = self.staged.lock().await.remove(&stage_key(from, id, ver)) {
            let _ = std::fs::remove_dir_all(s.dir);
        }
    }

    pub(super) async fn commit_staged(
        &self,
        from: Option<&Outside>,
        id: &str,
        ver: &str,
    ) -> AppResult<PathBuf> {
        let s = self
            .staged
            .lock()
            .await
            .remove(&stage_key(from, id, ver))
            .ok_or_else(|| not_in_registry(id))?;
        let fin = self.installed_dir(id, ver);
        if fin.exists() {
            std::fs::remove_dir_all(&fin).map_err(AppError::internal)?;
        }
        if let Some(p) = fin.parent() {
            std::fs::create_dir_all(p).map_err(AppError::internal)?;
        }
        std::fs::rename(&s.dir, &fin).map_err(AppError::internal)?;
        Ok(fin)
    }

    /// 설치하기 전에 사람이 볼 것. 공식 저장소 밖이면 온 곳과, 이어서 쓰게 될 지난 자료가 있는지도 알린다.
    pub(super) fn consent_payload(
        &self,
        from: Option<&Outside>,
        m: &Manifest,
        digest: &str,
    ) -> Value {
        let staged = self
            .staged
            .try_lock()
            .ok()
            .and_then(|all| Some(all.get(&stage_key(from, &m.id, &m.version))?.dir.clone()));
        let msgs = Messages::load(&staged.unwrap_or_default(), &self.lang());
        let kept = from.is_some()
            && !self.read_state().contains_key(&m.id)
            && self.ctx.paths.plugin_data_dir(&m.id).is_dir();
        json!({
            "status": "consent_required",
            "id": m.id, "version": m.version,
            "name": msgs.text(&m.name),
            "from": from, "kept_data": kept,
            "permissions": m.permissions, "requires": m.requires,
            "consent": digest,
        })
    }

    /// 설치된 플러그인을 다른 곳의 같은 id 로 바꾸지 않는다. 자료 · 비밀 · 권한이 id 에 묶여 있다.
    pub(super) fn guard_place(&self, id: &str, from: Option<&Outside>) -> AppResult<()> {
        let Some(st) = self.read_state().remove(id) else {
            return Ok(());
        };
        if Outside::same(st.from.as_ref(), from) {
            return Ok(());
        }
        let official = self.repo();
        let place = st.from.as_ref().map_or(official.as_str(), Outside::place);
        Err(
            AppError::conflict(format!("{id} is already installed from {place}")).with_key(
                "server.error.plugin_installed_elsewhere",
                vars(&[("id", id), ("place", place)]),
            ),
        )
    }

    /// 앱의 기본 기능이 된 플러그인은 새로 깔거나 켜지 않는다.
    pub(super) fn guard_live(&self, id: &str) -> AppResult<()> {
        if crate::superseded(id) && state::dev_dir(&self.ctx.paths, id).is_none() {
            return Err(AppError::forbidden(format!("{id} is part of the app"))
                .with_key("server.error.plugin_superseded", vars(&[("id", id)])));
        }
        Ok(())
    }

    pub(super) fn guard_installable(&self, id: &str) -> AppResult<()> {
        if id == crate::BUILTIN_ID {
            return Err(AppError::forbidden("built-in plugin")
                .with_key("server.error.plugin_builtin", vars(&[("id", id)])));
        }
        if let Some((dir, _)) = state::dev_dir(&self.ctx.paths, id) {
            if state::is_bundled(&dir) {
                return Err(AppError::forbidden("built-in plugin")
                    .with_key("server.error.plugin_builtin", vars(&[("id", id)])));
            }
            return Err(
                AppError::conflict(format!("{id} runs from a development folder"))
                    .with_key("server.error.plugin_dev", vars(&[("id", id)])),
            );
        }
        Ok(())
    }

    /// 설치. 권한 동의(`consent`)가 지문과 다르면 설치하지 않고 동의할 내용을 돌려준다.
    pub async fn install(
        &self,
        from: Option<&Outside>,
        id: &str,
        version: Option<&str>,
        consent: Option<&str>,
    ) -> AppResult<Value> {
        self.guard_installable(id)?;
        self.guard_live(id)?;
        self.guard_place(id, from)?;
        let reg = self.registry_for(from, false).await?;
        let p = self.find(&reg, id)?;
        let (v, asset) = self.pick(p, version)?;
        if from.is_some() && consent.is_none() {
            self.drop_staged(from, id, &v.version).await;
        }
        let m = self.stage(from, id, &v.version, asset).await?;
        let digest = m.consent_digest();
        if consent != Some(digest.as_str()) {
            return Ok(self.consent_payload(from, &m, &digest));
        }
        let _g = self.ops.lock().await;
        self.guard_place(id, from)?;
        self.commit_staged(from, id, &v.version).await?;
        self.switch_to(id, &v.version, &digest, from).await
    }

    /// 새 버전으로 올린다. 못 올렸으면 까닭을 남겨 화면이 다시 시도할 길과 함께 보인다.
    pub async fn update(&self, id: &str, consent: Option<&str>) -> AppResult<Value> {
        self.guard_installable(id)?;
        self.guard_live(id)?;
        let _one = self.updating.lock().await;
        let st = self
            .read_state()
            .get(id)
            .cloned()
            .ok_or_else(|| not_installed(id))?;
        if matches!(st.from, Some(Outside::File(_))) {
            return Ok(json!({"status": "current", "id": id, "version": st.version}));
        }
        let out = match self.registry_for(st.from.as_ref(), true).await {
            Ok(reg) => self.update_from(&reg, id, &st, consent, None).await,
            Err(e) => Err(e),
        };
        self.write_state(id, |s| {
            s.update_error = out.as_ref().err().map(|e| json!(e));
        });
        self.changed();
        out
    }

    /// `quiet` 이 있으면 받아만 두고, 플러그인이 그동안 쉬었을 때 바꾼다 (`waiting`).
    pub(super) async fn update_from(
        &self,
        reg: &Registry,
        id: &str,
        st: &PluginState,
        consent: Option<&str>,
        quiet: Option<Duration>,
    ) -> AppResult<Value> {
        let p = self.find(reg, id)?;
        let (v, asset) = self.pick(p, None)?;
        if st
            .version
            .as_deref()
            .is_some_and(|cur| !registry::newer(&v.version, cur))
        {
            return Ok(json!({"status": "current", "id": id, "version": st.version}));
        }
        let from = st.from.as_ref();
        let m = self.stage(from, id, &v.version, asset).await?;
        let digest = m.consent_digest();
        if st.granted.as_deref() != Some(digest.as_str()) && consent != Some(digest.as_str()) {
            return Ok(self.consent_payload(from, &m, &digest));
        }
        let _t = match quiet {
            Some(_) => Some(self.ticking.lock().await),
            None => None,
        };
        let _g = self.ops.lock().await;
        // 받는 동안 끄거나 지웠을 수 있다
        let now = self
            .read_state()
            .remove(id)
            .ok_or_else(|| not_installed(id))?;
        if let Some(d) = quiet
            && !(now.enabled && self.rested(id, d).await)
        {
            return Ok(json!({"status": "waiting", "id": id, "version": v.version}));
        }
        self.commit_staged(from, id, &v.version).await?;
        let out = self.switch_to(id, &v.version, &digest, from).await?;
        if !now.enabled {
            self.deactivate(id).await;
            self.update_state(id, |s| s.enabled = false)?;
        }
        Ok(out)
    }

    async fn rested(&self, id: &str, d: Duration) -> bool {
        self.instance(id)
            .await
            .is_none_or(|i| i.activity.quiet_for(d))
    }

    /// 새 버전을 켠다. 활성화가 실패하면 직전 버전으로 되돌린다.
    pub(super) async fn switch_to(
        &self,
        id: &str,
        ver: &str,
        granted: &str,
        from: Option<&Outside>,
    ) -> AppResult<Value> {
        let before = self.read_state().get(id).cloned().unwrap_or_default();
        let prev = before.version;
        let dir = self.installed_dir(id, ver);
        self.deactivate(id).await;
        match self.activate(&dir, false).await {
            Ok(inst) => {
                self.keep(id.to_string(), inst).await;
                let changed = prev.as_deref() != Some(ver);
                self.update_state(id, |s| {
                    if changed {
                        s.previous = prev.clone();
                    }
                    s.from = from.cloned();
                    s.version = Some(ver.to_string());
                    s.enabled = true;
                    s.error = None;
                    s.update_error = None;
                    s.held = None;
                    s.granted = Some(granted.to_string());
                })?;
                self.ctx.events.resolved(&update_subject(id));
                self.prune_versions(id, &[Some(ver.to_string()), prev.clone()]);
                self.changed();
                Ok(json!({"status": "installed", "id": id, "version": ver}))
            }
            Err(e) => {
                if prev.as_deref() != Some(ver) {
                    let _ = std::fs::remove_dir_all(&dir);
                }
                match &prev {
                    Some(p) if before.enabled => {
                        let back = self.start(&self.installed_dir(id, p), false).await;
                        if let Err(e2) = &back {
                            tracing::warn!(plugin = id, error = %e2, "rollback restart failed");
                        }
                        self.update_state(id, |s| s.error = back.err().map(|e2| e2.to_string()))?;
                    }
                    Some(_) => {}
                    None => {
                        let mut s = state::read_for_update(&self.ctx.paths)?;
                        s.remove(id);
                        state::write(&self.ctx.paths, &s)?;
                    }
                }
                if prev.is_some() {
                    self.update_state(id, |s| s.held = Some(ver.to_string()))?;
                    self.notice(
                        NoticeLevel::Error,
                        "plugins.notice_activate_failed",
                        json!({"id": id, "version": ver}),
                        "plugins",
                        id,
                    );
                }
                Err(e)
            }
        }
    }

    pub(super) fn prune_versions(&self, id: &str, keep: &[Option<String>]) {
        let Ok(rd) = std::fs::read_dir(self.ctx.paths.plugins_dir().join(id)) else {
            return;
        };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !keep.iter().flatten().any(|k| *k == n) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }

    pub async fn remove(&self, id: &str) -> AppResult<Value> {
        self.guard_installable(id)?;
        let _g = self.ops.lock().await;
        if !self.read_state().contains_key(id) {
            return Err(not_installed(id));
        }
        self.deactivate(id).await;
        let dir = self.ctx.paths.plugins_dir().join(id);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(AppError::internal)?;
        }
        let mut s = state::read_for_update(&self.ctx.paths)?;
        s.remove(id);
        state::write(&self.ctx.paths, &s)?;
        if let Ok(keys) = self.ctx.secrets.list(&state::secret_prefix(id)).await {
            for k in keys {
                let _ = self.ctx.secrets.delete(&k).await;
            }
        }
        self.ctx.events.resolved(&update_subject(id));
        self.changed();
        Ok(json!({"id": id, "removed": true}))
    }

    pub async fn toggle(&self, id: &str, enabled: bool) -> AppResult<Value> {
        let _g = self.ops.lock().await;
        if let Some((dir, _)) = state::dev_dir(&self.ctx.paths, id) {
            if enabled {
                self.start(&dir, true).await?
            } else {
                self.deactivate(id).await
            }
            if state::is_bundled(&dir) {
                state::set_off(&self.ctx.paths, id, !enabled)?;
                self.changed();
            }
            return Ok(json!({"id": id, "enabled": enabled, "dev": true}));
        }
        let st = self
            .read_state()
            .get(id)
            .cloned()
            .ok_or_else(|| not_installed(id))?;
        if enabled {
            self.guard_live(id)?;
            if st.delisted.as_deref() == Some("security") {
                return Err(delisted(id));
            }
            let ver = st.version.clone().ok_or_else(|| not_installed(id))?;
            let r = self.start(&self.installed_dir(id, &ver), false).await;
            self.update_state(id, |s| {
                s.enabled = true;
                s.error = r.as_ref().err().map(|e| e.to_string());
            })?;
            r?;
        } else {
            self.deactivate(id).await;
            self.update_state(id, |s| s.enabled = false)?;
        }
        self.changed();
        Ok(json!({"id": id, "enabled": enabled}))
    }
}
