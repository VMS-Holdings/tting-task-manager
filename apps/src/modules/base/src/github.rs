//! GitHub 저장소 주소 읽기.

/// `https://github.com/acme/shop.git` · `git@github.com:acme/shop` → `acme/shop`. GitHub 주소가 아니면 없다.
pub fn github_repo(url: &str) -> Option<String> {
    let u = url.trim().trim_end_matches('/').trim_end_matches(".git");
    let rest = u
        .strip_prefix("https://github.com/")
        .or_else(|| u.strip_prefix("http://github.com/"))
        .or_else(|| u.strip_prefix("git@github.com:"))
        .or_else(|| u.strip_prefix("ssh://git@github.com/"))?;
    let mut parts = rest.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    (parts.next().is_none() && !owner.is_empty() && !name.is_empty())
        .then(|| format!("{owner}/{name}"))
}

#[cfg(test)]
mod tests {
    use super::github_repo;

    #[test]
    fn reads_the_repository_of_an_address() {
        for u in [
            "https://github.com/acme/shop",
            "https://github.com/acme/shop.git",
            "https://github.com/acme/shop/",
            "git@github.com:acme/shop.git",
            "ssh://git@github.com/acme/shop.git",
        ] {
            assert_eq!(github_repo(u).as_deref(), Some("acme/shop"), "{u}");
        }
        for u in [
            "https://gitlab.com/acme/shop",
            "https://github.com/acme",
            "https://github.com/acme/shop/pull/3",
            "/Users/me/shop",
            "",
        ] {
            assert_eq!(github_repo(u), None, "{u}");
        }
    }
}
