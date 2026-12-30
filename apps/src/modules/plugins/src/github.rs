//! 등록한 저장소를 GitHub API 로 읽는다: 저장소 정보 · 커밋 · 사본 · 릴리스 · 릴리스 파일.
//! 비공개 저장소의 릴리스 파일은 웹 주소로 받을 수 없어 공개 저장소도 같은 API 로 받는다.

use std::time::Duration;

use futures::StreamExt;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use tting_task_manager_base::{AppError, AppResult, vars};

use crate::registry::Remote;

pub const NO_ACCESS: &str = "server.error.plugin_source_no_access";
const ASK_TIMEOUT: Duration = Duration::from_secs(20);
const JSON: &str = "application/vnd.github+json";
const PAGE: usize = 100;
const MAX_PAGES: usize = 10;
const MAX_ARCHIVE: usize = 200 * 1024 * 1024;

#[derive(Debug, Deserialize)]
pub struct RepoInfo {
    pub private: bool,
    pub default_branch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Release {
    pub html_url: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub id: u64,
    pub name: String,
    pub size: u64,
    /// `sha256:<hex>`
    #[serde(default)]
    pub digest: Option<String>,
}

/// 저장소 하나를 읽는 자리. 토큰은 읽을 수 있는 계정의 것이다.
pub struct Reader<'a> {
    pub remote: &'a Remote,
    pub repo: &'a str,
    pub token: Option<&'a str>,
}

impl Reader<'_> {
    fn unreachable(&self, why: impl std::fmt::Display) -> AppError {
        AppError::unavailable(format!("{}: {why}", self.repo)).with_key(
            "server.error.plugin_source_unreachable",
            vars(&[("repo", self.repo)]),
        )
    }

    /// `path` 는 `/repos/<repo>` 뒤의 조각들.
    async fn get(
        &self,
        path: &[&str],
        query: &str,
        accept: &str,
        timeout: Option<Duration>,
    ) -> AppResult<reqwest::Response> {
        let mut url = reqwest::Url::parse(&self.remote.api).map_err(AppError::internal)?;
        url.path_segments_mut()
            .map_err(|()| AppError::internal("bad API address"))?
            .push("repos")
            .extend(self.repo.split('/'))
            .extend(path);
        if !query.is_empty() {
            url.set_query(Some(query));
        }
        let mut req = self.remote.http.get(url).header("accept", accept);
        if let Some(t) = self.token {
            req = req.bearer_auth(t);
        }
        if let Some(t) = timeout {
            req = req.timeout(t);
        }
        let res = req
            .send()
            .await
            .map_err(|e| self.unreachable(e.without_url()))?;
        let status = res.status();
        if status.is_success() {
            return Ok(res);
        }
        let spent = res
            .headers()
            .get("x-ratelimit-remaining")
            .is_some_and(|v| v == "0");
        Err(match status {
            StatusCode::TOO_MANY_REQUESTS => self.limited(),
            StatusCode::FORBIDDEN if spent => self.limited(),
            StatusCode::UNAUTHORIZED
            | StatusCode::FORBIDDEN
            | StatusCode::NOT_FOUND
            | StatusCode::CONFLICT
            | StatusCode::UNPROCESSABLE_ENTITY => {
                AppError::not_found(format!("{}: {status}", self.repo))
                    .with_key(NO_ACCESS, vars(&[("repo", self.repo)]))
            }
            _ => self.unreachable(status),
        })
    }

    fn limited(&self) -> AppError {
        AppError::unavailable(format!("{}: GitHub rate limit", self.repo))
            .with_key("server.error.plugin_source_limited", Default::default())
    }

    pub async fn info(&self) -> AppResult<RepoInfo> {
        let res = self.get(&[], "", JSON, Some(ASK_TIMEOUT)).await?;
        res.json()
            .await
            .map_err(|e| self.unreachable(e.without_url()))
    }

    /// 브랜치의 맨 앞 커밋.
    pub async fn head(&self, branch: &str) -> AppResult<String> {
        let sha = self
            .get(
                &["commits", branch],
                "",
                "application/vnd.github.sha",
                Some(ASK_TIMEOUT),
            )
            .await?
            .text()
            .await
            .map_err(|e| self.unreachable(e.without_url()))?;
        let sha = sha.trim();
        if sha.len() >= 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            Ok(sha.to_string())
        } else {
            Err(self.unreachable("not a commit"))
        }
    }

    pub async fn releases(&self) -> AppResult<Vec<Release>> {
        let mut out = Vec::new();
        for page in 1..=MAX_PAGES {
            let query = format!("per_page={PAGE}&page={page}");
            let some: Vec<Release> = self
                .get(&["releases"], &query, JSON, Some(ASK_TIMEOUT))
                .await?
                .json()
                .await
                .map_err(|e| self.unreachable(e.without_url()))?;
            let last = some.len() < PAGE;
            out.extend(some);
            if last {
                break;
            }
        }
        Ok(out)
    }

    /// 그 커밋의 저장소 전체 (tar.gz).
    pub async fn archive(&self, sha: &str) -> AppResult<Vec<u8>> {
        let res = self.get(&["tarball", sha], "", JSON, None).await?;
        let mut body = Vec::new();
        let mut stream = res.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| self.unreachable(e.without_url()))?;
            if body.len() + chunk.len() > MAX_ARCHIVE {
                return Err(AppError::invalid(format!("{}: too large", self.repo))
                    .with_key("server.error.plugin_files_too_large", Default::default()));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }

    /// 릴리스에 올린 파일 하나.
    pub async fn asset(&self, id: u64) -> AppResult<reqwest::Response> {
        self.get(
            &["releases", "assets", &id.to_string()],
            "",
            "application/octet-stream",
            None,
        )
        .await
    }
}
