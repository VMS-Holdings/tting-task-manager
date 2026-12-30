//! 플러그인 소개: 목록의 표지와 상세 페이지의 글 · 그림 · 숏폼 영상. 묶음과 따로 언어마다 꾸러미 하나와 영상 하나로 릴리스하고 레지스트리가 주소와 SHA-256 을 적는다.

use std::collections::BTreeMap;

use base64::Engine;

use super::*;

const MAX_PACK: u64 = 20 * 1024 * 1024;
const MAX_SHORT: u64 = 12 * 1024 * 1024;

fn is_image_name(name: &str) -> bool {
    (1..=60).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn in_lang<'a>(all: &'a BTreeMap<String, Asset>, lang: &str) -> Option<&'a Asset> {
    all.get(lang).or_else(|| all.get("en"))
}

/// 꾸러미는 폴더로, 영상은 파일로 한 자리에 둔다. 하나를 새로 받을 때 그 종류의 지난 것만 지운다.
fn forget(home: &Path, which: impl Fn(&Path) -> bool) -> AppResult<()> {
    for e in std::fs::read_dir(home).map_err(AppError::internal)? {
        let p = e.map_err(AppError::internal)?.path();
        if !which(&p) {
            continue;
        }
        let gone = if p.is_dir() {
            std::fs::remove_dir_all(&p)
        } else {
            std::fs::remove_file(&p)
        };
        gone.map_err(AppError::internal)?;
    }
    Ok(())
}

impl PluginService {
    /// 화면 언어의 소개 글과 그림 이름 (`plugins.about`). 소개가 없는 플러그인은 null.
    pub async fn about(&self, id: &str) -> AppResult<Value> {
        let Some(dir) = self.about_dir(id).await? else {
            return Ok(Value::Null);
        };
        let text = std::fs::read(dir.join("about.json")).map_err(AppError::internal)?;
        serde_json::from_slice(&text).map_err(AppError::internal)
    }

    /// 소개 그림 하나 (`plugins.about_image`).
    pub async fn about_image(&self, id: &str, name: &str) -> AppResult<Value> {
        let missing = || AppError::not_found(format!("plugin {id} has no picture {name}"));
        if !is_image_name(name) {
            return Err(missing());
        }
        let dir = self.about_dir(id).await?.ok_or_else(missing)?;
        let bytes = std::fs::read(dir.join(format!("{name}.webp"))).map_err(|_| missing())?;
        let body = base64::engine::general_purpose::STANDARD.encode(bytes);
        Ok(json!({ "url": format!("data:image/webp;base64,{body}") }))
    }

    /// 화면 언어의 숏폼 영상 (`plugins.about_short`). 처음 볼 때 받아 두고, 언어나 영상이 바뀌면 지난 것을 지운다.
    pub async fn about_short(&self, id: &str) -> AppResult<Value> {
        let reg = self.registry(false).await?;
        let about = reg.plugins.iter().find(|p| p.id == id);
        let asset = about
            .and_then(|p| in_lang(&p.about.as_ref()?.shorts, &self.lang()))
            .ok_or_else(|| AppError::not_found(format!("plugin {id} has no video")))?;
        let home = self.about_home(id);
        let name = format!("{}.mp4", asset.sha256.to_ascii_lowercase());
        let lock = self.about_lock(id);
        let _one = lock.lock().await;
        let file = home.join(&name);
        if !file.is_file() {
            self.remote.check_url(&self.repo(), &asset.url)?;
            if asset.size > MAX_SHORT {
                return Err(AppError::invalid(format!("{id}: the video is too large")));
            }
            let body = crate::bundle::download(&self.remote.http, id, asset).await?;
            std::fs::create_dir_all(&home).map_err(AppError::internal)?;
            forget(&home, |p| p.is_file())?;
            let part = home.join(".part.mp4");
            std::fs::write(&part, body).map_err(AppError::internal)?;
            std::fs::rename(&part, &file).map_err(AppError::internal)?;
        }
        let bytes = std::fs::read(&file).map_err(AppError::internal)?;
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        Ok(json!({ "type": "video/mp4", "data": data }))
    }

    fn about_home(&self, id: &str) -> PathBuf {
        self.ctx.paths.plugins_dir().join(".about").join(id)
    }

    fn about_lock(&self, id: &str) -> Arc<Mutex<()>> {
        let mut all = self.about_locks.lock().expect("about locks");
        all.entry(id.to_string()).or_default().clone()
    }

    /// 꾸러미를 푼 폴더. 처음 볼 때 받고, 언어나 소개가 바뀌면 지난 것을 지운다.
    async fn about_dir(&self, id: &str) -> AppResult<Option<PathBuf>> {
        let reg = self.registry(false).await?;
        let Some(packs) = reg
            .plugins
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.about.as_ref())
            .map(|a| &a.packs)
        else {
            return Ok(None);
        };
        let Some(asset) = in_lang(packs, &self.lang()) else {
            return Ok(None);
        };
        let home = self.about_home(id);
        let dir = home.join(asset.sha256.to_ascii_lowercase());
        let lock = self.about_lock(id);
        let _one = lock.lock().await;
        if dir.join("about.json").is_file() {
            return Ok(Some(dir));
        }
        self.remote.check_url(&self.repo(), &asset.url)?;
        if asset.size > MAX_PACK {
            return Err(AppError::invalid(format!(
                "{id}: introduction is too large"
            )));
        }
        let body = crate::bundle::download(&self.remote.http, id, asset).await?;
        if home.is_dir() {
            forget(&home, |p| p.is_dir())?;
        }
        let part = home.join(".part");
        crate::bundle::unpack(id, &body, &part)?;
        std::fs::rename(&part, &dir).map_err(AppError::internal)?;
        Ok(Some(dir))
    }
}
