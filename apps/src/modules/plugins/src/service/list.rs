//! 설치된 플러그인 목록 (`plugins.list`).

use super::*;

impl PluginService {
    pub async fn list(&self) -> AppResult<Value> {
        let lang = self.lang();
        let st = self.read_state();
        let mut ids: Vec<String> = st.keys().cloned().collect();
        for d in state::dev_dirs(&self.ctx.paths) {
            if let Ok(m) = state::read_manifest(&d)
                && !ids.contains(&m.id)
            {
                ids.push(m.id);
            }
        }
        let secret_set: Vec<String> = self
            .ctx
            .secrets
            .list("plugins/")
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|k| k.as_str().to_string())
            .collect();
        let auto = self.ctx.config().plugins.auto_update;
        let mut items = Vec::new();
        for id in ids {
            if crate::superseded(&id) && state::dev_dir(&self.ctx.paths, &id).is_none() {
                continue;
            }
            let s = st.get(&id).cloned().unwrap_or_default();
            let inst = self.instance(&id).await;
            let found = match &inst {
                Some(i) => Some((i.dir.clone(), i.manifest.clone(), i.dev)),
                None => state::current_dir(&self.ctx.paths, &id),
            };
            let Some((dir, m, dev)) = found else {
                items.push(json!({"id": id, "name": id, "installed": true, "broken": true, "from": s.from, "error": s.error, "version": s.version}));
                continue;
            };
            let bundled = dev && state::is_bundled(&dir);
            let msgs = Messages::load(&dir, &lang);
            let reg = self.known(s.from.as_ref()).await;
            let update = reg.and_then(|r| self.newer_version(&r, &id, &s));
            let skills: Vec<String> = std::fs::read_dir(dir.join("skills"))
                .map(|rd| {
                    let mut v: Vec<String> = rd
                        .flatten()
                        .filter(|e| e.path().is_dir())
                        .map(|e| e.file_name().to_string_lossy().to_string())
                        .collect();
                    v.sort();
                    v
                })
                .unwrap_or_default();
            let mcp = m.mcp.as_ref().map(|x| {
                let commands: Map<String, Value> = ["claude", "codex", "gemini", "generic"]
                    .iter()
                    .filter_map(|c| {
                        Some((c.to_string(), json!(mcp_command(c, &x.name, &id).ok()?)))
                    })
                    .collect();
                json!({"name": x.name, "commands": commands})
            });
            items.push(json!({
                "id": id,
                "name": msgs.text(&m.name),
                "description": m.description.as_deref().map(|d| msgs.text(d)),
                "category": m.category,
                "from": s.from,
                "publisher": m.publisher.as_ref().filter(|_| s.from.is_none()),
                "version": m.version,
                "installed": true,
                "dev": dev && !bundled,
                "bundled": bundled,
                "active": inst.as_ref().is_some_and(|i| i.proc.as_ref().is_none_or(|p| p.is_alive())),
                "enabled": if bundled { !state::is_off(&self.ctx.paths, &id) } else { dev || s.enabled },
                "update_plan": update.as_ref().and_then(|v| updates::plan(auto, &s, v)),
                "update": update,
                "update_error": s.update_error,
                "error": if dev { self.dev_error(&id) } else { s.error },
                "delisted": s.delisted,
                "menu": m.menu.as_ref().map(|x| json!({"section": x.section, "label": msgs.text(&x.label)})),
                "app": m.app.as_ref().map(|a| {
                    let mut v = json!(a);
                    for w in v["widgets"].as_array_mut().into_iter().flatten() {
                        w["title"] = json!(msgs.text(w["title"].as_str().unwrap_or("")));
                    }
                    v
                }),
                "slots": m.slots,
                "ui": m.ui,
                "settings": m.settings.iter().map(|x| msgs.setting(x)).collect::<Vec<_>>(),
                "values": Value::Object(self.values(&m)),
                "secrets": m.secret_keys().iter().map(|k| json!({"key": k, "set": secret_set.contains(&state::secret_ref(&id, k))})).collect::<Vec<_>>(),
                "methods": inst.as_ref().map(|i| i.methods.clone()).unwrap_or_default(),
                "skills": skills,
                "mcp": mcp,
                "permissions": m.permissions,
                "requires": m.requires,
                "platforms": m.platforms,
            }));
        }
        Ok(json!({"items": items, "dev": !state::sideload_dirs(&self.ctx.paths).is_empty()}))
    }
}
