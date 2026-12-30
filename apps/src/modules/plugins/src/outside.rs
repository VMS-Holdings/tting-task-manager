//! 공식 저장소 밖에서 온 플러그인: 어디서 왔는가와, 사람이 넣은 GitHub 저장소 주소 읽기.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

/// 설치한 플러그인이 온 곳. 공식 저장소에서 온 것은 `None` 으로 둔다.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outside {
    /// 등록한 GitHub 저장소 `owner/name`
    Repo(String),
    /// 고른 zip · tar.gz 파일이나 폴더의 이름. 새 버전을 확인할 곳이 없다
    File(String),
}

impl Outside {
    pub fn place(&self) -> &str {
        match self {
            Self::Repo(s) | Self::File(s) => s,
        }
    }

    /// 말없이 바꿔도 되는 같은 곳인가. 파일은 이름이 달라도 사람이 고른 것이라 같게 본다.
    pub fn same(a: Option<&Self>, b: Option<&Self>) -> bool {
        match (a, b) {
            (Some(Self::File(_)), Some(Self::File(_))) => true,
            (Some(Self::Repo(a)), Some(Self::Repo(b))) => a.eq_ignore_ascii_case(b),
            (a, b) => a == b,
        }
    }
}

static OWNER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$").unwrap());
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9._-]{1,100}$").unwrap());

#[derive(Debug, PartialEq, Eq)]
pub struct Address {
    pub repo: String,
    /// `/tree/` 뒤의 글. 브랜치 이름에도 `/` 가 들어가서 어디까지가 브랜치인지는 GitHub 에 물어야 안다
    pub tree: Option<String>,
}

impl Address {
    /// 브랜치일 수 있는 이름, 긴 것부터. 적지 않았으면 기본 브랜치(`None`) 하나.
    pub fn branches(&self) -> Vec<Option<String>> {
        let Some(tree) = &self.tree else {
            return vec![None];
        };
        let parts: Vec<&str> = tree.split('/').collect();
        (1..=parts.len())
            .rev()
            .map(|n| Some(parts[..n].join("/")))
            .collect()
    }
}

/// `owner/name` · GitHub 저장소의 웹 주소(안쪽 화면이어도 된다) · `git@github.com:owner/name.git`.
pub fn parse_address(text: &str) -> Option<Address> {
    const HOSTS: [&str; 6] = [
        "https://github.com/",
        "http://github.com/",
        "https://www.github.com/",
        "ssh://git@github.com/",
        "git@github.com:",
        "github.com/",
    ];
    let text = text.trim();
    let web = HOSTS.iter().find_map(|h| {
        text.get(..h.len())
            .filter(|t| t.eq_ignore_ascii_case(h))
            .map(|_| &text[h.len()..])
    });
    let path = web.unwrap_or(text);
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let mut parts = path.trim_matches('/').split('/');
    let owner = parts.next()?;
    let name = parts.next()?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    if !OWNER.is_match(owner) || !NAME.is_match(name) || name.chars().all(|c| c == '.') {
        return None;
    }
    let rest: Vec<&str> = parts.collect();
    if web.is_none() && !rest.is_empty() {
        return None;
    }
    let tree = match rest.split_first() {
        Some((&"tree", b)) if !b.is_empty() && b.iter().all(|s| !matches!(*s, "" | "." | "..")) => {
            Some(b.join("/"))
        }
        _ => None,
    };
    Some(Address {
        repo: format!("{owner}/{name}"),
        tree,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_way_to_write_a_repository() {
        for text in [
            "acme/plugins",
            " https://github.com/acme/plugins ",
            "https://github.com/acme/plugins.git",
            "https://GitHub.com/acme/plugins/",
            "github.com/acme/plugins/releases/tag/v1?x=1#y",
            "git@github.com:acme/plugins.git",
            "ssh://git@github.com/acme/plugins.git",
        ] {
            let a = parse_address(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(a.repo, "acme/plugins", "{text}");
            assert_eq!(a.branches(), [None], "{text}");
        }
    }

    #[test]
    fn a_branch_may_have_slashes() {
        let a = parse_address("https://github.com/acme/plugins/tree/feature/x/plugins/hello");
        let names: Vec<String> = a.unwrap().branches().into_iter().flatten().collect();
        assert_eq!(names[0], "feature/x/plugins/hello");
        assert!(names.contains(&"feature/x".to_string()));
        assert_eq!(names.last().unwrap(), "feature");
    }

    #[test]
    fn other_places_are_not_repositories() {
        for text in [
            "",
            "acme",
            "acme/plugins/extra",
            "https://gitlab.com/acme/plugins",
            "https://github.com/acme",
            "https://github.com/acme/..",
            "https://github.com.evil.com/acme/plugins",
            "/Users/me/plugins",
            "../plugins",
            "a b/c",
        ] {
            assert_eq!(parse_address(text), None, "{text}");
        }
    }

    #[test]
    fn same_place() {
        let repo = |s: &str| Some(Outside::Repo(s.into()));
        let file = |s: &str| Some(Outside::File(s.into()));
        assert!(Outside::same(None, None));
        assert!(Outside::same(
            repo("Acme/x").as_ref(),
            repo("acme/x").as_ref()
        ));
        assert!(Outside::same(
            file("a.zip").as_ref(),
            file("b.zip").as_ref()
        ));
        assert!(!Outside::same(None, repo("acme/x").as_ref()));
        assert!(!Outside::same(
            file("acme/x").as_ref(),
            repo("acme/x").as_ref()
        ));
    }
}
