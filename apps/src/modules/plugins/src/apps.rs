//! 플러그인이 어느 앱에서 되는가: `plugin.json` 과 레지스트리의 `apps`. tting-os 와 tting-task-manager 가 한 저장소를 쓴다.

use std::collections::BTreeMap;

use crate::registry::newer;

/// 앱 이름 → 그 앱의 최소 버전
pub type Apps = BTreeMap<String, String>;

pub const OWN: &str = "tting-task-manager";
const TTING_OS: &str = "tting-os";
/// `apps` 를 적지 않은 플러그인은 `minAppVersion` 이 이 번호까지면 tting-os 에서도 된다. 그 앱의 `TASK_MANAGER_VERSION` 과 같다.
const SHARED: &str = "0.1.154";

/// 플러그인이 요구하는 버전과 견줄 이 앱의 번호. 개발 빌드는 None 이고 견주지 않는다.
#[derive(Debug, Clone, Copy, Default)]
pub struct Host<'a>(pub Option<&'a str>);

/// 이 앱에서 못 쓰는 까닭.
#[derive(Debug, Clone, PartialEq)]
pub enum Lack {
    /// 이 앱의 것이 아니다
    App,
    /// 이 앱의 이 버전부터 된다
    Version(String),
}

impl Host<'_> {
    pub fn lacks(&self, apps: &Apps, min: Option<&str>) -> Option<Lack> {
        let needs = match apps.get(OWN) {
            Some(v) => v.as_str(),
            None if apps.is_empty() => min?,
            None => return Some(Lack::App),
        };
        self.0
            .filter(|h| newer(needs, h))
            .map(|_| Lack::Version(needs.to_string()))
    }
}

/// 되는 앱의 이름. 이 앱을 앞에 둔다.
pub fn names(apps: &Apps, min: Option<&str>) -> Vec<String> {
    if apps.is_empty() {
        let shared = min.is_none_or(|m| !newer(m, SHARED)).then_some(TTING_OS);
        return [OWN]
            .into_iter()
            .chain(shared)
            .map(str::to_string)
            .collect();
    }
    let mut names: Vec<String> = apps.keys().cloned().collect();
    names.sort_by_key(|n| n != OWN);
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: Host<'_> = Host(Some("0.1.170"));

    fn apps(list: &[(&str, &str)]) -> Apps {
        list.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn apps_decides_when_it_is_written() {
        let both = apps(&[(TTING_OS, "0.1.0"), (OWN, "0.1.150")]);
        assert_eq!(HOST.lacks(&both, Some("0.1.150")), None);
        assert_eq!(names(&both, Some("0.1.150")), [OWN, TTING_OS]);

        let later = apps(&[(TTING_OS, "0.1.0"), (OWN, "0.2.0")]);
        let needs = Some(Lack::Version("0.2.0".into()));
        assert_eq!(HOST.lacks(&later, Some("0.2.0")), needs);
        assert_eq!(Host::default().lacks(&later, None), None);

        // 옛 앱이 받지 않게 닿을 수 없는 번호를 적은 tting-os 전용
        let other = apps(&[(TTING_OS, "0.1.0")]);
        assert_eq!(HOST.lacks(&other, Some("99.0.0")), Some(Lack::App));
        assert_eq!(Host::default().lacks(&other, None), Some(Lack::App));
        assert_eq!(names(&other, Some("99.0.0")), [TTING_OS]);
    }

    #[test]
    fn without_apps_the_minimum_version_decides() {
        let none = Apps::new();
        assert_eq!(HOST.lacks(&none, None), None);
        assert_eq!(HOST.lacks(&none, Some("0.1.170")), None);
        let needs = Some(Lack::Version("0.1.171".into()));
        assert_eq!(HOST.lacks(&none, Some("0.1.171")), needs);
        assert_eq!(names(&none, Some("0.1.154")), [OWN, TTING_OS]);
        assert_eq!(names(&none, Some("0.1.158")), [OWN]);
    }
}
