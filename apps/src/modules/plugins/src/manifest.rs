//! `plugin.json` (tting-task-manager 매니페스트 v1) 검증.
//! 모르는 `manifestVersion` 은 거부, 모르는 `slots` · `settings[].type` 은 조용히 버린다.

use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use serde_json::{Map, Value, json};

pub const MANIFEST_VERSIONS: [u64; 2] = [1, 2];
/// 플러그인 설정은 `config.yml` 의 `plugins.<id>` 에 있어서, 앱이 그 자리에 쓰는 이름은 id 가 될 수 없다.
const RESERVED: [&str; 5] = [
    "repo",
    "channel",
    "auto_update",
    "sources",
    "github_token_secret_ref",
];
const SETTING_TYPES: [&str; 8] = [
    "select", "toggle", "text", "time", "number", "vault", "model", "secret",
];
const KNOWN_SLOTS: [&str; 1] = ["today"];
const CATEGORIES: [&str; 4] = ["productivity", "communication", "developer", "other"];
const FILESYSTEM: [&str; 3] = ["data", "vault:read", "vault:write"];
const VIEW_SLOTS: [&str; 6] = [
    "tasks.view",
    "today.view",
    "people.view",
    "note.view",
    "graph.view",
    "trigger.view",
];
const DEFAULT_VIEW_ORDER: i64 = 100;
/// 앱 아이콘 바탕색의 이름. 화면이 이 이름의 색을 안다.
const APP_TILES: [&str; 8] = [
    "amber", "coral", "green", "blue", "teal", "rose", "slate", "ink",
];
const APP_SIDE: std::ops::RangeInclusive<u64> = 320..=4000;
const WIDGET_CELLS: std::ops::RangeInclusive<u64> = 1..=4;
const MAX_WIDGETS: usize = 8;
const MAX_FILE_TYPES: usize = 20;

static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9_]{1,40}$").unwrap());
static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+\.\d+\.\d+$").unwrap());
static RANGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\^(\d+)\.(\d+)$").unwrap());
static KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9_]{0,40}$").unwrap());
static TIME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([01]\d|2[0-3]):[0-5]\d$").unwrap());
static MCP_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9-]{0,40}$").unwrap());
static APP_ICON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9-]{0,40}$").unwrap());
static FILE_EXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9]{1,10}(\.[a-z0-9]{1,10})?$").unwrap());
static VIEW_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9_]{0,40}$").unwrap());
static VIEW_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9_]{1,40}\.[a-z][a-z0-9_]{0,40}$").unwrap());
static RUN_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._+-]{0,63}$").unwrap());
static PLATFORM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(windows|macos|linux)-(x64|arm64)$|^any$").unwrap());

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Menu {
    pub section: String,
    pub label: String,
    pub header: Header,
}

/// 메뉴 화면의 제목 줄을 그리는 쪽: 앱(`app`) 또는 플러그인(`own`).
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Header {
    #[default]
    App,
    Own,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Server {
    pub bin: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct McpSpec {
    pub name: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Permissions {
    pub network: Vec<String>,
    pub filesystem: Vec<String>,
    pub run: Vec<String>,
    /// 앱 RPC 범위와 사람이 누르는 동작 (`crate::access`). 비면 지문에서 빠져 예전 동의가 그대로 맞는다.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub app: Vec<String>,
    /// 범위마다 플러그인이 적은 이유 (`$t:` 키). 승인 창에 보인다.
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub reasons: Map<String, Value>,
}

/// `contributes.views[]` — 셸이 비워 둔 보기 자리에 그리는 화면.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct View {
    pub slot: String,
    pub id: String,
    pub label: String,
    pub icon: Option<String>,
    pub entry: String,
    pub order: i64,
    /// 가져가려는 보기 `<plugin>.<view>`.
    pub replaces: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Requires {
    pub plugins: Vec<Value>,
    pub mcp: Vec<Value>,
}

/// 앱으로 보이는 플러그인의 선언. 아이콘과 여는 파일을 쓰고, 창 크기 · 위젯은 받아 두기만 한다.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct App {
    /// 아이콘 이름. 화면이 모르는 이름이면 기본 아이콘을 쓴다.
    pub icon: String,
    pub tile: String,
    pub dock: bool,
    pub width: Option<u64>,
    pub height: Option<u64>,
    pub widgets: Vec<AppWidget>,
    /// 이 앱으로 여는 파일의 확장자 (앞의 점 없이, 소문자). `slides.md` 처럼 점이 들면 이름 끝으로 본다
    pub files: Vec<String>,
}

/// 위젯 하나. 격자 칸 수로 크기를 적는다.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AppWidget {
    pub id: String,
    pub title: String,
    pub entry: String,
    pub w: u64,
    pub h: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub version: String,
    pub manifest_version: u64,
    pub min_app_version: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub category: String,
    pub publisher: Option<String>,
    pub channel: String,
    pub server: Option<Server>,
    pub ui: Option<String>,
    pub menu: Option<Menu>,
    pub slots: Vec<String>,
    /// 검증된 설정. 원래 JSON 모양 그대로 화면이 그린다.
    pub settings: Vec<Value>,
    pub mcp: Option<McpSpec>,
    /// 다른 플러그인이 부를 수 있는 호출.
    pub provides: Vec<String>,
    pub requires: Requires,
    pub permissions: Permissions,
    pub platforms: Vec<String>,
    pub views: Vec<View>,
    pub app: Option<App>,
}

impl Manifest {
    pub fn setting(&self, key: &str) -> Option<&Value> {
        self.settings.iter().find(|s| s["key"] == key)
    }

    /// 기본값 묶음 (`secret` 은 빠진다).
    pub fn defaults(&self) -> Map<String, Value> {
        self.settings
            .iter()
            .filter(|s| s["type"] != "secret")
            .map(|s| {
                (
                    s["key"].as_str().unwrap_or("").to_string(),
                    s["default"].clone(),
                )
            })
            .collect()
    }

    pub fn secret_keys(&self) -> Vec<String> {
        self.settings
            .iter()
            .filter(|s| s["type"] == "secret")
            .filter_map(|s| s["key"].as_str().map(str::to_string))
            .collect()
    }

    /// `other` 의 `method` 를 불러도 되는가. 안 되면 까닭.
    pub(crate) fn may_call(&self, other: &Manifest, method: &str) -> Result<(), String> {
        let id = &other.id;
        let range = self
            .requires
            .plugins
            .iter()
            .find(|r| r["id"] == id.as_str())
            .map(|r| r["range"].as_str().unwrap_or(""))
            .ok_or_else(|| format!("{id} is not in requires.plugins"))?;
        if !in_range(&other.version, range) {
            return Err(format!("{id} {} is not in range {range:?}", other.version));
        }
        if !other.provides.iter().any(|p| p == method) {
            return Err(format!("{id} does not provide {method}"));
        }
        Ok(())
    }

    /// 데이터 폴더의 파일을 사용자와 주고받겠다고 밝혔는가.
    pub fn keeps_files(&self) -> bool {
        self.permissions.filesystem.iter().any(|f| f == "data")
    }

    /// vault 접근 범위: `write` > `read` > 없음.
    pub fn vault_access(&self) -> Option<&'static str> {
        let fs = &self.permissions.filesystem;
        if fs.iter().any(|f| f == "vault:write") {
            Some("write")
        } else if fs.iter().any(|f| f == "vault:read") {
            Some("read")
        } else {
            None
        }
    }

    /// 사용자가 동의하는 범위(권한 + 요구)의 지문. 바뀌면 다시 묻는다.
    pub fn consent_digest(&self) -> String {
        let body = json!({ "permissions": self.permissions, "requires": self.requires });
        tting_task_manager_base::hash::sha256_hex(body.to_string())[..16].to_string()
    }

    pub fn supports(&self, platform: &str) -> bool {
        self.platforms.is_empty() || self.platforms.iter().any(|p| p == platform || p == "any")
    }
}

/// `^0.1` 은 0.1.x, `^1.2` 는 1.2.0 부터 2.0.0 앞까지. 다른 꼴은 어느 버전과도 맞지 않는다.
fn in_range(version: &str, range: &str) -> bool {
    let Some(c) = RANGE.captures(range) else {
        return false;
    };
    let nums = |s: &str| -> Vec<u64> { s.split('.').filter_map(|x| x.parse().ok()).collect() };
    let (Ok(major), Ok(minor)) = (c[1].parse::<u64>(), c[2].parse::<u64>()) else {
        return false;
    };
    match nums(version)[..] {
        [a, b, _] if major == 0 => a == 0 && b == minor,
        [a, b, _] => a == major && b >= minor,
        _ => false,
    }
}

fn rel_path(field: &str, v: &Value) -> Result<Option<String>, String> {
    match v {
        Value::Null => Ok(None),
        Value::String(s) if s.is_empty() => Ok(None),
        Value::String(s) => {
            if s.starts_with('/')
                || s.contains('\\')
                || s.contains(':')
                || s.contains('\0')
                || s.split('/').any(|c| c == "..")
            {
                return Err(format!("{field}: must be a path inside the plugin ({s})"));
            }
            Ok(Some(s.clone()))
        }
        _ => Err(format!("{field}: must be a string")),
    }
}

fn app(v: Option<&Value>) -> Result<Option<App>, String> {
    let o = match v {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Object(o)) => o,
        _ => return Err("app must be an object".into()),
    };
    let icon = o
        .get("icon")
        .and_then(Value::as_str)
        .filter(|i| APP_ICON.is_match(i))
        .ok_or("app.icon is missing or bad")?
        .to_string();
    let tile = match o.get("tile").and_then(Value::as_str) {
        None => "slate".to_string(),
        Some(t) if APP_TILES.contains(&t) => t.to_string(),
        Some(t) => return Err(format!("app.tile: unknown color {t}")),
    };
    let side = |k: &str| match o.get("window").and_then(|w| w.get(k)) {
        None | Some(Value::Null) => Ok(None),
        Some(n) => n
            .as_u64()
            .filter(|n| APP_SIDE.contains(n))
            .map(Some)
            .ok_or(format!("app.window.{k}: out of range")),
    };
    Ok(Some(App {
        icon,
        tile,
        dock: o.get("dock").and_then(Value::as_bool).unwrap_or(false),
        width: side("width")?,
        height: side("height")?,
        widgets: app_widgets(o.get("widgets"))?,
        files: app_files(o.get("files"))?,
    }))
}

fn app_files(v: Option<&Value>) -> Result<Vec<String>, String> {
    let exts = str_list(v, "app.files")?;
    if exts.len() > MAX_FILE_TYPES || exts.iter().any(|e| !FILE_EXT.is_match(e)) {
        return Err("app.files: a short list of lowercase extensions without the dot".into());
    }
    Ok(exts)
}

fn app_widgets(v: Option<&Value>) -> Result<Vec<AppWidget>, String> {
    let list = match v {
        None | Some(Value::Null) => return Ok(vec![]),
        Some(Value::Array(a)) if a.len() <= MAX_WIDGETS => a,
        _ => return Err("app.widgets must be a short list".into()),
    };
    let mut out: Vec<AppWidget> = Vec::new();
    for w in list {
        let id = w["id"]
            .as_str()
            .filter(|i| VIEW_ID.is_match(i))
            .ok_or("app.widgets: bad id")?
            .to_string();
        if out.iter().any(|x| x.id == id) {
            return Err(format!("app.widgets: {id} is listed twice"));
        }
        let cells = |k: &str| {
            w[k].as_u64()
                .filter(|n| WIDGET_CELLS.contains(n))
                .ok_or(format!("app.widgets.{id}.{k}: out of range"))
        };
        out.push(AppWidget {
            title: w["title"]
                .as_str()
                .filter(|t| !t.trim().is_empty())
                .ok_or(format!("app.widgets.{id}: title is missing"))?
                .to_string(),
            entry: rel_path("app.widgets.entry", &w["entry"])?
                .ok_or(format!("app.widgets.{id}: entry is missing"))?,
            w: cells("w")?,
            h: cells("h")?,
            id,
        });
    }
    Ok(out)
}

fn opt_str(m: &Map<String, Value>, k: &str) -> Result<Option<String>, String> {
    match m.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        _ => Err(format!("{k}: must be a string")),
    }
}

fn str_list(v: Option<&Value>, field: &str) -> Result<Vec<String>, String> {
    match v {
        None | Some(Value::Null) => Ok(vec![]),
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| {
                x.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("{field}: strings only"))
            })
            .collect(),
        _ => Err(format!("{field}: must be an array")),
    }
}

fn obj_list(v: Option<&Value>, field: &str) -> Result<Vec<Value>, String> {
    match v {
        None | Some(Value::Null) => Ok(vec![]),
        Some(Value::Array(a)) if a.iter().all(Value::is_object) => Ok(a.clone()),
        _ => Err(format!("{field}: must be an array of objects")),
    }
}

/// `plugin.json` 원문 검증.
pub fn parse(text: &str) -> Result<Manifest, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("plugin.json: {e}"))?;
    validate(&v)
}

fn validate(v: &Value) -> Result<Manifest, String> {
    let m = v.as_object().ok_or("plugin.json must be an object")?;
    let s = |k: &str| m.get(k).and_then(Value::as_str).map(str::to_string);
    let id = s("id").ok_or("id is missing")?;
    if !ID.is_match(&id) {
        return Err(format!("bad id: {id}"));
    }
    if RESERVED.contains(&id.as_str()) {
        return Err(format!("{id} is a name the app uses"));
    }
    let version = s("version").ok_or("version is missing")?;
    if !VERSION.is_match(&version) {
        return Err(format!("bad version: {version}"));
    }
    let manifest_version = m
        .get("manifestVersion")
        .and_then(Value::as_u64)
        .ok_or("manifestVersion is missing")?;
    if !MANIFEST_VERSIONS.contains(&manifest_version) {
        return Err(format!("unsupported manifestVersion: {manifest_version}"));
    }
    let min_app_version = opt_str(m, "minAppVersion")?;
    if let Some(v) = &min_app_version
        && !VERSION.is_match(v)
    {
        return Err(format!("bad minAppVersion: {v}"));
    }
    let name = s("name")
        .filter(|n| !n.trim().is_empty())
        .ok_or("name is missing")?;
    let description = opt_str(m, "description")?;
    let category = s("category")
        .filter(|c| CATEGORIES.contains(&c.as_str()))
        .unwrap_or_else(|| "other".into());
    let publisher = opt_str(m, "publisher")?;
    let channel = match s("channel").as_deref() {
        None | Some("stable") => "stable".to_string(),
        Some("beta") => "beta".to_string(),
        Some(c) => return Err(format!("bad channel: {c}")),
    };
    let server = match m.get("server") {
        None | Some(Value::Null) => None,
        Some(Value::Object(o)) => {
            let bin = rel_path("server.bin", o.get("bin").unwrap_or(&Value::Null))?
                .ok_or("server.bin is missing")?;
            Some(Server {
                bin,
                args: str_list(o.get("args"), "server.args")?,
            })
        }
        _ => return Err("server must be an object".into()),
    };
    let ui = rel_path("ui", m.get("ui").unwrap_or(&Value::Null))?;
    let menu = match m.get("menu") {
        None | Some(Value::Null) => None,
        Some(Value::Object(o)) => Some(Menu {
            section: o
                .get("section")
                .and_then(Value::as_str)
                .ok_or("menu.section is missing")?
                .into(),
            label: o
                .get("label")
                .and_then(Value::as_str)
                .ok_or("menu.label is missing")?
                .into(),
            header: match o.get("header") {
                None | Some(Value::Null) => Header::App,
                Some(h) => match h.as_str() {
                    Some("app") => Header::App,
                    Some("own") => Header::Own,
                    _ => return Err(format!("bad menu.header: {h}")),
                },
            },
        }),
        _ => return Err("menu must be an object".into()),
    };
    let slots: Vec<String> = str_list(m.get("slots"), "slots")?
        .into_iter()
        .filter(|x| KNOWN_SLOTS.contains(&x.as_str()))
        .collect();
    let slots = if ui.is_none() { vec![] } else { slots };
    let mut settings: Vec<Value> = Vec::new();
    for st in obj_list(m.get("settings"), "settings")? {
        if let Some(ok) = validate_setting(&st)? {
            if settings.iter().any(|x| x["key"] == ok["key"]) {
                return Err(format!("duplicate setting key: {}", ok["key"]));
            }
            settings.push(ok);
        }
    }
    let mcp = match m.get("mcp") {
        None | Some(Value::Null) => None,
        Some(Value::Object(o)) => {
            let name = o
                .get("name")
                .and_then(Value::as_str)
                .ok_or("mcp.name is missing")?;
            if !MCP_NAME.is_match(name) {
                return Err(format!("bad mcp.name: {name}"));
            }
            if server.is_none() {
                return Err("mcp needs server".into());
            }
            Some(McpSpec {
                name: name.into(),
                args: str_list(o.get("args"), "mcp.args")?,
            })
        }
        _ => return Err("mcp must be an object".into()),
    };
    let provides = obj_list(m.get("provides"), "provides")?
        .iter()
        .filter_map(|p| p["method"].as_str().map(str::to_string))
        .collect();
    let req = m.get("requires").and_then(Value::as_object);
    let requires = Requires {
        plugins: obj_list(req.and_then(|r| r.get("plugins")), "requires.plugins")?,
        mcp: obj_list(req.and_then(|r| r.get("mcp")), "requires.mcp")?,
    };
    let perm = m.get("permissions").and_then(Value::as_object);
    let permissions = Permissions {
        network: str_list(perm.and_then(|p| p.get("network")), "permissions.network")?,
        filesystem: str_list(
            perm.and_then(|p| p.get("filesystem")),
            "permissions.filesystem",
        )?,
        run: str_list(perm.and_then(|p| p.get("run")), "permissions.run")?,
        app: str_list(perm.and_then(|p| p.get("app")), "permissions.app")?,
        reasons: match perm.and_then(|p| p.get("reasons")) {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(o)) if o.values().all(Value::is_string) => o.clone(),
            _ => return Err("permissions.reasons must map scopes to strings".into()),
        },
    };
    if let Some(a) = permissions.app.iter().find(|a| !crate::access::is_known(a)) {
        return Err(format!("unknown app permission: {a}"));
    }
    if let Some(f) = permissions
        .filesystem
        .iter()
        .find(|f| !FILESYSTEM.contains(&f.as_str()))
    {
        return Err(format!("unknown filesystem permission: {f}"));
    }
    if let Some(r) = permissions.run.iter().find(|r| !RUN_NAME.is_match(r)) {
        return Err(format!("run permission must be a program name: {r}"));
    }
    let platforms = str_list(m.get("platforms"), "platforms")?;
    if let Some(p) = platforms.iter().find(|p| !PLATFORM.is_match(p)) {
        return Err(format!("unknown platform: {p}"));
    }
    let views = views(m.get("contributes"))?;
    let app = app(m.get("app"))?;
    if app.is_some() && (ui.is_none() || menu.is_none()) {
        return Err("app: needs ui and menu".into());
    }
    Ok(Manifest {
        id,
        version,
        manifest_version,
        min_app_version,
        name,
        description,
        category,
        publisher,
        channel,
        server,
        ui,
        menu,
        slots,
        settings,
        mcp,
        provides,
        requires,
        permissions,
        platforms,
        views,
        app,
    })
}

fn views(contributes: Option<&Value>) -> Result<Vec<View>, String> {
    let list = contributes.and_then(|c| c.get("views"));
    let mut out: Vec<View> = Vec::new();
    for v in obj_list(list, "contributes.views")? {
        let slot = v["slot"].as_str().unwrap_or_default();
        if !VIEW_SLOTS.contains(&slot) {
            continue;
        }
        let id = v["id"].as_str().unwrap_or_default();
        if !VIEW_ID.is_match(id) {
            return Err(format!("bad contributes.views id: {id}"));
        }
        if out.iter().any(|x| x.id == id) {
            return Err(format!("duplicate view id: {id}"));
        }
        let label = v["label"]
            .as_str()
            .filter(|l| !l.trim().is_empty())
            .ok_or_else(|| format!("contributes.views {id}: label is missing"))?;
        let entry = rel_path("contributes.views.entry", &v["entry"])?
            .ok_or_else(|| format!("contributes.views {id}: entry is missing"))?;
        let replaces = match v.get("replaces") {
            None | Some(Value::Null) => None,
            Some(Value::String(r)) if VIEW_KEY.is_match(r) => Some(r.clone()),
            Some(r) => return Err(format!("bad contributes.views replaces: {r}")),
        };
        out.push(View {
            slot: slot.into(),
            id: id.into(),
            label: label.into(),
            icon: v["icon"].as_str().map(str::to_string),
            entry,
            order: v["order"].as_i64().unwrap_or(DEFAULT_VIEW_ORDER),
            replaces,
        });
    }
    Ok(out)
}

/// 설정 하나. 모르는 type 이면 `None` (버린다).
fn validate_setting(st: &Value) -> Result<Option<Value>, String> {
    let o = st.as_object().ok_or("settings[] must be objects")?;
    let ty = o.get("type").and_then(Value::as_str).unwrap_or("");
    if !SETTING_TYPES.contains(&ty) {
        return Ok(None);
    }
    let key = o
        .get("key")
        .and_then(Value::as_str)
        .ok_or("settings[].key is missing")?;
    if !KEY.is_match(key) || key == "skills" {
        return Err(format!("bad setting key: {key}"));
    }
    o.get("label")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("settings.{key}.label is missing"))?;
    let options = match o.get("options") {
        None | Some(Value::Null) => vec![],
        Some(Value::Array(a)) => a.clone(),
        _ => return Err(format!("settings.{key}.options must be an array")),
    };
    if ty == "select" && options.is_empty() {
        return Err(format!("settings.{key}: select needs options"));
    }
    if ty == "select" && !options.iter().all(|x| x.is_string() || x.is_number()) {
        return Err(format!(
            "settings.{key}: options must be strings or numbers"
        ));
    }
    if ty == "number" {
        let min = o.get("min").and_then(Value::as_f64);
        let max = o.get("max").and_then(Value::as_f64);
        let (Some(min), Some(max)) = (min, max) else {
            return Err(format!("settings.{key}: number needs min and max"));
        };
        if min > max {
            return Err(format!("settings.{key}: min > max"));
        }
    }
    if ty == "text"
        && let Some(p) = o.get("pattern").and_then(Value::as_str)
    {
        Regex::new(p).map_err(|e| format!("settings.{key}.pattern: {e}"))?;
    }
    let mut out = st.clone();
    out["options"] = Value::Array(options);
    if !out.get("description").is_some_and(Value::is_string) {
        out["description"] = Value::Null;
    }
    if ty == "secret" {
        out["default"] = Value::Null;
        return Ok(Some(out));
    }
    let default = o.get("default").cloned().unwrap_or(Value::Null);
    check_value(&out, &default).map_err(|e| format!("settings.{key}.default: {e}"))?;
    Ok(Some(out))
}

/// 설정값 검증 (`plugins.configure`). `secret` 은 여기서 받지 않는다.
pub fn check_value(setting: &Value, v: &Value) -> Result<(), String> {
    let ty = setting["type"].as_str().unwrap_or("");
    let options = setting["options"].as_array().cloned().unwrap_or_default();
    match ty {
        "select" if !options.contains(v) => Err(format!("{v} is not an option")),
        "select" => Ok(()),
        "toggle" => v
            .as_bool()
            .map(|_| ())
            .ok_or("must be true or false".into()),
        "text" => {
            let s = v.as_str().ok_or("must be text")?;
            if let Some(n) = setting["maxLength"].as_u64()
                && s.chars().count() as u64 > n
            {
                return Err(format!("at most {n} characters"));
            }
            if let Some(p) = setting["pattern"].as_str()
                && !s.is_empty()
                && !Regex::new(p).map_err(|e| e.to_string())?.is_match(s)
            {
                return Err(format!("does not match {p}"));
            }
            Ok(())
        }
        "time" => match v.as_str() {
            Some(s) if TIME.is_match(s) => Ok(()),
            _ => Err("24-hour HH:MM".into()),
        },
        "number" => {
            let n = v.as_f64().ok_or("must be a number")?;
            let min = setting["min"].as_f64().unwrap_or(f64::MIN);
            let max = setting["max"].as_f64().unwrap_or(f64::MAX);
            if n < min || n > max {
                return Err(format!("between {min} and {max}"));
            }
            Ok(())
        }
        "vault" => {
            let s = v.as_str().ok_or("must be text")?;
            if s.is_empty()
                || s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                Ok(())
            } else {
                Err("bad vault name".into())
            }
        }
        "model" => {
            let s = v.as_str().ok_or("must be text")?;
            if options.iter().any(|o| o == v)
                || tting_task_manager_base::chat_models::is_valid_model_setting(s)
            {
                Ok(())
            } else {
                Err("bad model name".into())
            }
        }
        _ => Err(format!("cannot set {ty} here")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn base() -> Value {
        json!({"id":"hello","version":"0.1.1","manifestVersion":1,"minAppVersion":"0.1.0","name":"$t:name",
               "description":"$t:description","category":"developer","publisher":"tting official","channel":"stable",
               "server":{"bin":"bin/hello","args":[]},"ui":"ui/index.html","menu":{"section":"tools","label":"$t:menu"},
               "slots":["today","future"],
               "settings":[{"key":"speed","label":"$t:s.speed","type":"number","default":1.5,"min":0.5,"max":3},
                           {"key":"voice","label":"$t:s.voice","type":"select","options":["a","b"],"default":"a"},
                           {"key":"model","label":"$t:s.model","type":"model","options":["off"],"default":"off"},
                           {"key":"api_key","label":"$t:s.key","type":"secret"},
                           {"key":"color","label":"$t:s.color","type":"color","default":"#fff"}],
               "mcp":{"name":"hello","args":["mcp"]},
               "requires":{"plugins":[],"mcp":[]},
               "permissions":{"network":[],"filesystem":["data","vault:read"],"run":["ffmpeg"]},
               "platforms":["macos-arm64","linux-x64"]})
    }

    #[test]
    fn accepts_and_drops_unknown() {
        let m = validate(&base()).unwrap();
        assert_eq!(m.slots, vec!["today"]);
        assert_eq!(m.settings.len(), 4, "모르는 type 은 버린다");
        assert_eq!(m.secret_keys(), vec!["api_key"]);
        assert!(!m.defaults().contains_key("api_key"));
        assert_eq!(m.vault_access(), Some("read"));
        assert!(m.supports("macos-arm64") && !m.supports("windows-x64"));
        assert_eq!(m.server.as_ref().unwrap().bin, "bin/hello");
    }

    #[test]
    fn rejects() {
        let bad = |f: &dyn Fn(&mut Value)| {
            let mut v = base();
            f(&mut v);
            validate(&v).is_err()
        };
        assert!(bad(&|v| v["manifestVersion"] = json!(3)));
        assert!(bad(&|v| v["id"] = json!("Bad-Id")));
        assert!(bad(&|v| v["id"] = json!("sources")));
        assert!(bad(&|v| v["version"] = json!("1.0")));
        assert!(bad(&|v| v["server"]["bin"] = json!("../evil")));
        assert!(bad(&|v| v["server"]["bin"] = json!("/abs/bin")));
        assert!(bad(&|v| v["ui"] = json!("C:\\ui\\index.html")));
        assert!(bad(&|v| v["settings"][0]["key"] = json!("skills")));
        assert!(bad(&|v| v["settings"][0]["default"] = json!(9)));
        assert!(bad(&|v| v["permissions"]["filesystem"] = json!(["home"])));
        assert!(bad(&|v| v["permissions"]["run"] = json!(["/bin/sh"])));
        assert!(bad(&|v| v["platforms"] = json!(["beos-x64"])));
        assert!(bad(&|v| v["channel"] = json!("nightly")));
        assert!(!bad(&|v| v["mcp"] = Value::Null));
        for header in [json!("none"), json!(""), json!(true), json!("Own")] {
            assert!(bad(&|v| v["menu"]["header"] = header.clone()), "{header}");
        }
    }

    #[test]
    fn a_plugin_calls_only_what_another_provides() {
        let giver = |version: &str, provides: Value| {
            let mut v = base();
            v["id"] = json!("giver");
            v["version"] = json!(version);
            v["provides"] = provides;
            validate(&v).unwrap()
        };
        let reader = |plugins: Value| {
            let mut v = base();
            v["requires"]["plugins"] = plugins;
            validate(&v).unwrap()
        };
        let given = json!([{"method": "share.total", "about": "One total."}]);
        let asks = reader(json!([{"id": "giver", "range": "^0.1"}]));
        assert!(
            asks.may_call(&giver("0.1.9", given.clone()), "share.total")
                .is_ok()
        );
        let no =
            |m: &Manifest, other: &Manifest, method: &str| m.may_call(other, method).unwrap_err();
        assert!(
            no(&asks, &giver("0.1.9", given.clone()), "entries.delete")
                .contains("does not provide")
        );
        assert!(
            no(&asks, &giver("0.1.9", Value::Null), "share.total").contains("does not provide")
        );
        assert!(no(&asks, &giver("0.2.0", given.clone()), "share.total").contains("not in range"));
        let blind = reader(json!([{"id": "giver"}]));
        assert!(no(&blind, &giver("0.1.9", given.clone()), "share.total").contains("not in range"));
        assert!(
            no(&reader(json!([])), &giver("0.1.9", given), "share.total")
                .contains("requires.plugins")
        );
    }

    #[test]
    fn ranges() {
        for (version, range, fits) in [
            ("0.1.0", "^0.1", true),
            ("0.1.12", "^0.1", true),
            ("0.0.9", "^0.1", false),
            ("0.2.0", "^0.1", false),
            ("1.1.0", "^0.1", false),
            ("1.2.0", "^1.2", true),
            ("1.9.3", "^1.2", true),
            ("1.1.9", "^1.2", false),
            ("2.2.0", "^1.2", false),
            ("0.1.0", "0.1.0", false),
            ("0.1.0", "", false),
        ] {
            assert_eq!(in_range(version, range), fits, "{version} {range}");
        }
    }

    #[test]
    fn the_app_draws_the_header_unless_the_plugin_owns_it() {
        let header = |h: Option<Value>| {
            let mut v = base();
            if let Some(h) = h {
                v["menu"]["header"] = h;
            }
            validate(&v).unwrap().menu.unwrap().header
        };
        assert_eq!(header(None), Header::App);
        assert_eq!(header(Some(Value::Null)), Header::App);
        assert_eq!(header(Some(json!("app"))), Header::App);
        assert_eq!(header(Some(json!("own"))), Header::Own);
    }

    #[test]
    fn views_and_app_permissions() {
        let mut v = base();
        v["permissions"]["app"] = json!(["tasks:read", "app.finish"]);
        v["contributes"] = json!({"views": [
            {"slot": "tasks.view", "id": "folder", "label": "$t:view", "entry": "ui/folder.html", "order": 40},
            {"slot": "tasks.view", "id": "list", "label": "$t:list", "entry": "ui/list.html", "replaces": "window.list"},
            {"slot": "someday", "id": "x", "label": "$t:x", "entry": "ui/x.html"}
        ]});
        let m = validate(&v).unwrap();
        assert_eq!(m.views.len(), 2, "모르는 자리는 버린다");
        assert_eq!(m.views[1].order, DEFAULT_VIEW_ORDER);
        assert_eq!(m.views[1].replaces.as_deref(), Some("window.list"));
        let bad = |f: &dyn Fn(&mut Value)| {
            let mut w = v.clone();
            f(&mut w);
            validate(&w).is_err()
        };
        assert!(bad(&|w| w["permissions"]["app"] = json!(["settings:write"])));
        assert!(bad(
            &|w| w["contributes"]["views"][0]["entry"] = json!("../x.html")
        ));
        assert!(bad(
            &|w| w["contributes"]["views"][1]["replaces"] = json!("list")
        ));
        assert!(bad(
            &|w| w["contributes"]["views"][1]["id"] = json!("folder")
        ));
    }

    #[test]
    fn empty_app_permissions_keep_the_old_digest() {
        let a = validate(&base()).unwrap();
        let mut v = base();
        v["permissions"]["app"] = json!([]);
        assert_eq!(validate(&v).unwrap().consent_digest(), a.consent_digest());
        v["permissions"]["app"] = json!(["tasks:read"]);
        assert_ne!(validate(&v).unwrap().consent_digest(), a.consent_digest());
    }

    #[test]
    fn consent_digest_follows_permissions() {
        let a = validate(&base()).unwrap();
        let mut v = base();
        v["version"] = json!("0.2.0");
        assert_eq!(validate(&v).unwrap().consent_digest(), a.consent_digest());
        v["permissions"]["network"] = json!(["api.example.com"]);
        assert_ne!(validate(&v).unwrap().consent_digest(), a.consent_digest());
    }

    #[test]
    fn values() {
        let m = validate(&base()).unwrap();
        let model = m.setting("model").unwrap();
        assert!(check_value(model, &json!("off")).is_ok());
        assert!(check_value(model, &json!("bad model!")).is_err());
        assert!(check_value(m.setting("api_key").unwrap(), &json!("x")).is_err());
        let t = json!({"type":"time","options":[]});
        assert!(check_value(&t, &json!("07:30")).is_ok());
        assert!(check_value(&t, &json!("25:00")).is_err());
        let n = m.setting("speed").unwrap();
        assert!(check_value(n, &json!(4)).is_err());
        assert!(check_value(m.setting("voice").unwrap(), &json!("c")).is_err());
    }

    proptest! {
        // 검증을 통과한 매니페스트의 경로에는 탈출이 없고, 키는 규칙을 지킨다.
        #[test]
        fn validated_is_safe(bin in "[a-z./:\\\\]{0,12}", id in "[a-zA-Z_0-9]{0,12}", mv in 0u64..4, key in "[a-z_]{0,8}") {
            let mut v = base();
            v["server"]["bin"] = json!(bin);
            v["id"] = json!(id);
            v["manifestVersion"] = json!(mv);
            v["settings"][0]["key"] = json!(key);
            if let Ok(m) = validate(&v) {
                prop_assert!(MANIFEST_VERSIONS.contains(&m.manifest_version));
                prop_assert!(ID.is_match(&m.id));
                if let Some(s) = &m.server {
                    prop_assert!(!s.bin.starts_with('/') && !s.bin.split('/').any(|c| c == "..") && !s.bin.contains('\\'));
                }
                for st in &m.settings {
                    let k = st["key"].as_str().unwrap();
                    prop_assert!(KEY.is_match(k) && k != "skills");
                }
            }
        }
    }

    #[test]
    fn an_app_declares_its_icon_and_needs_a_screen_to_show() {
        let base = |app: &str| {
            format!(
                r#"{{"id":"calc","version":"1.0.0","manifestVersion":2,"name":"Calc","ui":"ui","menu":{{"section":"tools","label":"Calc"}},"app":{app}}}"#
            )
        };
        let m = parse(&base(r#"{"icon":"calculator","tile":"teal","dock":true,"window":{"width":360,"height":520}}"#)).unwrap();
        let a = m.app.unwrap();
        assert_eq!(
            (a.icon.as_str(), a.tile.as_str(), a.dock),
            ("calculator", "teal", true)
        );
        assert_eq!((a.width, a.height), (Some(360), Some(520)));

        let plain = parse(&base(r#"{"icon":"calculator"}"#))
            .unwrap()
            .app
            .unwrap();
        assert_eq!(
            (plain.tile.as_str(), plain.dock, plain.width),
            ("slate", false, None)
        );

        assert!(parse(&base(r#"{"icon":"Bad Icon"}"#)).is_err());
        assert!(parse(&base(r#"{"icon":"calculator","tile":"neon"}"#)).is_err());
        assert!(parse(&base(r#"{"icon":"calculator","window":{"width":10}}"#)).is_err());

        let with = parse(&base(r#"{"icon":"calculator","widgets":[{"id":"quick","title":"Quick","entry":"ui/widget.html","w":2,"h":1}]}"#)).unwrap();
        let w = &with.app.unwrap().widgets[0];
        assert_eq!(
            (w.id.as_str(), w.entry.as_str(), w.w, w.h),
            ("quick", "ui/widget.html", 2, 1)
        );
        assert!(parse(&base(r#"{"icon":"calculator","widgets":[{"id":"quick","title":"Quick","entry":"../x.html","w":2,"h":1}]}"#)).is_err());
        assert!(parse(&base(r#"{"icon":"calculator","widgets":[{"id":"quick","title":"Quick","entry":"ui/widget.html","w":9,"h":1}]}"#)).is_err());

        let opens = parse(&base(r#"{"icon":"table","files":["tsv","tab"]}"#)).unwrap();
        assert_eq!(opens.app.unwrap().files, vec!["tsv", "tab"]);
        assert!(parse(&base(r#"{"icon":"table","files":[".TSV"]}"#)).is_err());
        assert!(parse(&base(r#"{"icon":"table","files":["slides.md"]}"#)).is_ok());
        let no_ui = r#"{"id":"calc","version":"1.0.0","manifestVersion":2,"name":"Calc","app":{"icon":"calculator"}}"#;
        assert!(parse(no_ui).is_err());
    }
}
