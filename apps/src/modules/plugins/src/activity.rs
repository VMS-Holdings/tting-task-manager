//! 플러그인이 쉬고 있는가. 앱이 스스로 버전을 바꿀 때 하던 일과 쓰던 화면을 끊지 않으려고 본다.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 앱이 스스로 보내는 요청. 쓰는 것으로 치지 않는다.
const UPKEEP: [&str; 5] = [
    "activate",
    "config_changed",
    "dispose",
    "lang_changed",
    "tick",
];

#[derive(Default)]
pub struct Activity {
    used: Mutex<Option<Instant>>,
    running: AtomicUsize,
    upkeep: AtomicUsize,
}

impl Activity {
    pub fn touch(&self) {
        *self.used.lock().expect("plugin activity") = Some(Instant::now());
    }

    pub fn request(self: &Arc<Self>, method: &str) -> Busy {
        let upkeep = UPKEEP.contains(&method);
        self.begin(upkeep, !upkeep)
    }

    /// 플러그인이 앱에 청한 일 하나. `tick` 을 처리하며 청한 것은 끝나기만 기다리고 쓴 것으로 치지 않는다.
    pub fn reverse(self: &Arc<Self>) -> Busy {
        let in_upkeep = self.upkeep.load(Ordering::SeqCst) > 0;
        self.begin(false, !in_upkeep)
    }

    pub fn quiet_for(&self, d: Duration) -> bool {
        let used = *self.used.lock().expect("plugin activity");
        self.running.load(Ordering::SeqCst) == 0 && used.is_none_or(|t| t.elapsed() >= d)
    }

    fn begin(self: &Arc<Self>, upkeep: bool, uses: bool) -> Busy {
        let busy = Busy {
            of: self.clone(),
            upkeep,
            uses,
        };
        busy.count().fetch_add(1, Ordering::SeqCst);
        busy
    }
}

pub struct Busy {
    of: Arc<Activity>,
    upkeep: bool,
    uses: bool,
}

impl Busy {
    fn count(&self) -> &AtomicUsize {
        if self.upkeep {
            &self.of.upkeep
        } else {
            &self.of.running
        }
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        if self.uses {
            self.of.touch();
        }
        self.count().fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(300);

    #[test]
    fn a_job_keeps_it_busy_and_a_tick_does_not() {
        let a = Arc::new(Activity::default());
        assert!(a.quiet_for(LONG), "한 번도 쓰지 않았다");

        let tick = a.request("tick");
        let asked = a.reverse();
        assert!(
            !a.quiet_for(Duration::ZERO),
            "tick 이 청한 일도 끝나기를 기다린다"
        );
        drop(asked);
        drop(tick);
        assert!(a.quiet_for(LONG), "주기 작업은 쓴 것으로 치지 않는다");

        let job = a.reverse();
        assert!(!a.quiet_for(Duration::ZERO));
        drop(job);
        assert!(a.quiet_for(Duration::ZERO));
        assert!(!a.quiet_for(LONG), "방금까지 일했다");
    }

    #[test]
    fn a_call_from_the_screen_counts_as_use() {
        let a = Arc::new(Activity::default());
        let call = a.request("call");
        assert!(!a.quiet_for(Duration::ZERO));
        drop(call);
        assert!(!a.quiet_for(LONG));
    }
}
