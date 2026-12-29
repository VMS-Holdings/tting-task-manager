//! 같은 사용자의 프로세스끼리만 주고받는 RPC. 누구나 열고 흉내 낼 수 있는 앱 포트와 달리, 답이 앱 서버에서 온 것임을 믿을 수 있다.
//! 한 번 붙어 한 줄로 묻고 한 줄로 받는다. 부른 쪽이 끊으면 하던 일을 버린다.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_platform::{LocalListener, LocalStream, connect_local, local_endpoint};

use crate::{Rpc, open_envelope};

const ENDPOINT_FILE: &str = "endpoint";
const LINE_MAX: u64 = 64 * 1024 * 1024;
const PAUSE: Duration = Duration::from_secs(1);

/// `dir` 에 적어 둔 통로의 주소. 먼저 끝나는 서버가 뒤에 뜬 서버의 것을 지우지 않게 자기 것만 지운다.
struct Sign {
    file: PathBuf,
    endpoint: String,
}

impl Drop for Sign {
    fn drop(&mut self) {
        if std::fs::read_to_string(&self.file).is_ok_and(|e| e == self.endpoint) {
            let _ = std::fs::remove_file(&self.file);
        }
    }
}

fn open(dir: &Path) -> io::Result<(LocalListener, Sign)> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir)?;
    let id = tting_task_manager_base::ids::new_id();
    let endpoint = local_endpoint(&dir.join(&id), &id)?;
    let listener = LocalListener::bind(&endpoint)?;
    let file = dir.join(ENDPOINT_FILE);
    std::fs::write(&file, &endpoint)?;
    Ok((listener, Sign { file, endpoint }))
}

/// `dir` 은 이 통로만 쓴다. 버려질 때까지 돈다.
pub async fn serve_local(dir: &Path, rpc: Arc<Rpc>) -> io::Result<()> {
    let (mut listener, _sign) = open(dir)?;
    loop {
        match listener.accept().await {
            Ok(s) => {
                let rpc = rpc.clone();
                tokio::spawn(async move {
                    if let Err(e) = answer(s, &rpc).await {
                        tracing::debug!(error = %e, "local rpc left");
                    }
                });
            }
            Err(e) => {
                tracing::warn!(error = %e, "local rpc accept failed");
                tokio::time::sleep(PAUSE).await;
            }
        }
    }
}

async fn answer(s: LocalStream, rpc: &Rpc) -> io::Result<()> {
    let (r, mut w) = s.split();
    let mut r = BufReader::new(r.take(LINE_MAX));
    let mut line = String::new();
    r.read_line(&mut line).await?;
    let body: Value = serde_json::from_str(&line)?;
    let method = body["method"].as_str().unwrap_or_default();
    let said = tokio::select! {
        v = rpc.call_envelope(method, body["args"].clone()) => v,
        () = left(&mut r) => return Ok(()),
    };
    w.write_all(format!("{said}\n").as_bytes()).await?;
    w.flush().await?;
    // Windows 의 파이프는 먼저 닫으면 아직 읽지 않은 답이 사라질 수 있다
    let _ = tokio::time::timeout(PAUSE, left(&mut r)).await;
    Ok(())
}

async fn left(r: &mut (impl AsyncRead + Unpin)) {
    let _ = r.read_u8().await;
}

/// 앱 서버가 꺼져 있으면 `None`.
pub async fn call_local(dir: &Path, method: &str, args: Value) -> AppResult<Option<Value>> {
    let Ok(endpoint) = std::fs::read_to_string(dir.join(ENDPOINT_FILE)) else {
        return Ok(None);
    };
    let Ok(s) = connect_local(&endpoint).await else {
        return Ok(None);
    };
    let lost = |e: io::Error| AppError::unavailable(format!("local rpc: {e}"));
    let (r, mut w) = s.split();
    let body = json!({"method": method, "args": args});
    w.write_all(format!("{body}\n").as_bytes())
        .await
        .map_err(lost)?;
    w.flush().await.map_err(lost)?;
    let mut line = String::new();
    let mut r = BufReader::new(r.take(LINE_MAX));
    r.read_line(&mut line).await.map_err(lost)?;
    open_envelope(serde_json::from_str(&line)?, &[]).map(Some)
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc;

    use super::*;

    struct Dropped(mpsc::UnboundedSender<()>);

    impl Drop for Dropped {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    fn rpc(dropped: mpsc::UnboundedSender<()>) -> Arc<Rpc> {
        let mut r = Rpc::new();
        r.on("echo", |v| async move { Ok(v) });
        r.on("wait", move |_| {
            let d = Dropped(dropped.clone());
            async move {
                let _d = d;
                std::future::pending().await
            }
        });
        Arc::new(r)
    }

    async fn up(dir: &Path) {
        for _ in 0..500 {
            if dir.join(ENDPOINT_FILE).exists() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("never up");
    }

    #[tokio::test]
    async fn it_answers_and_drops_the_work_when_the_caller_hangs_up() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("hook");
        assert_eq!(call_local(&dir, "echo", json!(1)).await.unwrap(), None);

        let (tx, mut dropped) = mpsc::unbounded_channel();
        let (d, r) = (dir.clone(), rpc(tx));
        let server = tokio::spawn(async move { serve_local(&d, r).await });
        up(&dir).await;
        let long = json!({"text": "가\n".repeat(200_000)});
        let got = call_local(&dir, "echo", long.clone()).await.unwrap();
        assert_eq!(got, Some(long));
        assert!(call_local(&dir, "gone", json!({})).await.is_err());

        let brief = Duration::from_millis(300);
        let call = call_local(&dir, "wait", json!({}));
        assert!(tokio::time::timeout(brief, call).await.is_err());
        dropped.recv().await.unwrap();

        server.abort();
        let _ = server.await;
        assert_eq!(call_local(&dir, "echo", json!(1)).await.unwrap(), None);
    }

    #[tokio::test]
    async fn an_older_server_that_ends_late_leaves_the_new_one_reachable() {
        let tmp = tempfile::tempdir().unwrap();
        let old = open(tmp.path()).unwrap();
        let new = open(tmp.path()).unwrap();
        drop(old);
        let at = std::fs::read_to_string(tmp.path().join(ENDPOINT_FILE)).unwrap();
        assert_eq!(at, new.1.endpoint);
        connect_local(&at).await.unwrap();
        drop(new);
        assert!(!tmp.path().join(ENDPOINT_FILE).exists());
    }
}
