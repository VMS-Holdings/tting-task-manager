//! 설정의 내 소개 · 내 말투 · 싫어하는 것을 규칙 글로 만든다. 대화 · Run · 예약 프롬프트가 같이 쓴다.

use tting_task_manager_base::AppResult;
use tting_task_manager_config::Config;
use tting_task_manager_runtime::Ctx;
use tting_task_manager_skills::slots;

const SKILL: &str = "app-sessions/app-mcp-instructions";

fn filled(v: &Option<String>) -> Option<String> {
    let v = v.as_deref()?.trim();
    (!v.is_empty()).then(|| v.to_string())
}

/// 적어 둔 것이 하나도 없으면 `None`.
pub fn about_me(ctx: &Ctx) -> AppResult<Option<String>> {
    let p = ctx.config().profile;
    let (about, tone, avoid) = (filled(&p.about), filled(&p.tone), filled(&p.avoid));
    if about.is_none() && tone.is_none() && avoid.is_none() {
        return Ok(None);
    }
    let slots = slots! {"about" => about, "tone" => tone, "avoid" => avoid};
    ctx.skills.get().render(SKILL, "about-me", &slots).map(Some)
}

/// 적은 글이 바뀌면 달라지는 값. 쉬는 CLI 를 다시 띄울지 여기에 견준다.
pub(crate) fn mark(cfg: &Config) -> String {
    let p = &cfg.profile;
    let all = [&p.about, &p.tone, &p.avoid].map(|v| filled(v).unwrap_or_default());
    all.join("\u{1f}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tting_task_manager_testkit::TestCtx;

    #[test]
    fn only_what_is_written_becomes_a_rule() {
        let t = TestCtx::new("profile:\n  tone: 짧은 존댓말\n  avoid: '  '\n");
        let got = about_me(&t.ctx).unwrap().unwrap();
        assert!(got.contains("짧은 존댓말"), "{got}");
        assert!(!got.contains("dislike") && !got.contains("{{"), "{got}");
        let empty = TestCtx::new("profile:\n  about: ''\n");
        assert!(about_me(&empty.ctx).unwrap().is_none());
        assert_ne!(mark(&t.ctx.config()), mark(&empty.ctx.config()));
    }
}
