//! tting 계정에 연결해 둔 커넥터. tting 클라우드의 에이전트 · 워크플로우가 쓰는 것이라 여기서는 이름과 상태만 읽는다.

use serde::{Deserialize, Serialize};
use serde_json::json;
use tting_task_manager_base::AppResult;

use crate::live::{LiveTting, contract, tool_error};
use crate::paths;

#[derive(Debug, Serialize, Deserialize)]
pub struct Connector {
    pub name: String,
    pub connections: Vec<Connection>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Connection {
    #[serde(rename(deserialize = "connectionId"))]
    pub id: String,
    /// `personal` 은 본인만, `workspace` 는 같은 워크스페이스가 함께 쓴다.
    pub scope: String,
    pub alias: String,
    pub usable: bool,
    /// 쓸 수 없을 때 고칠 길: `reconnect` · `retry_later` · `contact_operator`.
    pub remedy: Option<String>,
}

#[derive(Deserialize)]
struct Listed {
    items: Vec<Connector>,
}

impl LiveTting {
    /// 연결이 하나라도 있는 커넥터. 카탈로그에만 있는 것은 뺀다.
    pub async fn connectors(&self) -> AppResult<Vec<Connector>> {
        let mut s = self.session().await?;
        let v = s
            .call(paths::TOOL_LIST_CONNECTORS, json!({}))
            .await
            .map_err(tool_error)?;
        let listed: Listed =
            serde_json::from_value(v).map_err(|e| contract(paths::TOOL_LIST_CONNECTORS, e))?;
        let mut items = listed.items;
        items.retain(|c| !c.connections.is_empty());
        Ok(items)
    }
}
