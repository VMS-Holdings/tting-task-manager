//! macOS 의 `ps`. 다른 사용자의 프로세스는 앱이 직접 읽지 못한다. `ps` 는 관리자 권한으로 돌아 모두 읽는다.

use std::collections::HashMap;
use std::process::Command;

use tting_task_manager_base::{AppError, AppResult};

use super::Proc;

struct Row {
    pid: u32,
    parent: u32,
    mem: u64,
    cpu_ms: u64,
    started: u64,
    user: String,
    path: String,
}

fn run(args: &[&str]) -> AppResult<String> {
    let out = Command::new("/bin/ps")
        .args(args)
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .output()
        .map_err(|e| AppError::unavailable(format!("ps: {e}")))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// 비어 있는 칸을 채운다. 앱이 읽은 값은 그대로 둔다.
pub(super) fn fill(items: &mut [Proc]) -> AppResult<()> {
    if items.iter().all(|p| p.started > 0) {
        return Ok(());
    }
    let text = run(&["-axww", "-o", "pid=,ppid=,rss=,time=,lstart=,user=,comm="])?;
    let mut rows: HashMap<u32, Row> = text.lines().filter_map(row).map(|r| (r.pid, r)).collect();
    for p in items.iter_mut().filter(|p| p.started == 0) {
        let Some(r) = rows.remove(&p.pid) else {
            continue;
        };
        p.parent = p.parent.or(Some(r.parent));
        p.started = r.started;
        p.cpu_ms = Some(r.cpu_ms);
        p.mem = Some(r.mem);
        p.user = Some(r.user);
        p.path.get_or_insert(r.path);
    }
    Ok(())
}

pub(super) fn started(pid: u32) -> AppResult<Option<u64>> {
    let text = run(&["-o", "lstart=", "-p", &pid.to_string()])?;
    let w: Vec<&str> = text.split_whitespace().collect();
    Ok(when(&w))
}

/// CPU 를 나눠 받는 순서. 배경 작업으로 낮추면 4 아래로 간다.
pub(super) fn priority(pid: u32) -> AppResult<Option<i32>> {
    Ok(run(&["-o", "pri=", "-p", &pid.to_string()])?
        .trim()
        .parse()
        .ok())
}

fn row(line: &str) -> Option<Row> {
    let mut rest = line.trim_start();
    let mut word = || {
        let (w, tail) = rest.split_once(char::is_whitespace)?;
        rest = tail.trim_start();
        Some(w)
    };
    let (pid, parent, rss, time) = (word()?, word()?, word()?, word()?);
    let lstart = [word()?, word()?, word()?, word()?, word()?];
    let user = word()?.to_string();
    Some(Row {
        pid: pid.parse().ok()?,
        parent: parent.parse().ok()?,
        mem: rss.parse::<u64>().ok()? * 1024,
        cpu_ms: cpu_ms(time)?,
        started: when(&lstart)?,
        user,
        path: rest.trim_end().to_string(),
    })
}

/// `337:40.62` · `1:02:03.45` 를 밀리초로.
fn cpu_ms(s: &str) -> Option<u64> {
    let (whole, part) = s.split_once('.')?;
    let secs = whole
        .split(':')
        .try_fold(0, |n, x| Some(n * 60 + x.parse::<u64>().ok()?))?;
    Some(secs * 1000 + part.parse::<u64>().ok()? * 10)
}

/// `Mon Dec 21 16:22:31 2026` (UTC) 를 1970년부터의 초로.
fn when(w: &[&str]) -> Option<u64> {
    const MONTHS: &str = "JanFebMarAprMayJunJulAugSepOctNovDec";
    let [_, month, day, time, year] = w else {
        return None;
    };
    let month = MONTHS.find(month)? as i64 / 3 + 1;
    let (day, year) = (day.parse::<i64>().ok()?, year.parse::<i64>().ok()?);
    let secs = time
        .split(':')
        .try_fold(0, |n, x| Some(n * 60 + x.parse::<i64>().ok()?))?;
    // 3월을 한 해의 처음으로 두면 윤일이 맨 끝에 온다
    let (y, m) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 1 - 719_468;
    u64::try_from(days * 86_400 + secs).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_with_spaces_in_the_path() {
        let r = row("  399     1  81200 337:40.62 Thu Dec 31 23:59:59 2026     _windowserver    /Library/Some App/Contents/MacOS/Some App").unwrap();
        assert_eq!((r.pid, r.parent, r.mem), (399, 1, 81200 * 1024));
        assert_eq!(r.cpu_ms, (337 * 60 + 40) * 1000 + 620);
        assert_eq!(r.started, 1_798_761_599);
        assert_eq!(r.user, "_windowserver");
        assert_eq!(r.path, "/Library/Some App/Contents/MacOS/Some App");
    }

    #[test]
    fn times() {
        assert_eq!(cpu_ms("1:02:03.45"), Some(3_723_450));
        assert_eq!(when(&["Thu", "Jan", "1", "00:00:00", "1970"]), Some(0));
        assert_eq!(
            when(&["Tue", "Feb", "29", "12:00:00", "2028"]),
            Some(1_835_438_400)
        );
        assert_eq!(when(&[]), None);
    }
}
