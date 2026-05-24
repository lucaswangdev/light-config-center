use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use md5;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio::sync::oneshot;
use tracing::info;

// ============================================================================
// Models
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub id: Option<i64>,
    pub group_name: String,
    pub data_id: String,
    pub content: String,
    pub version: i64,
    pub md5: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateConfigRequest {
    pub group_name: String,
    pub data_id: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateConfigRequest {
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PollQuery {
    pub version: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PollResponse {
    pub changed: bool,
    pub config: Option<Config>,
}

// ============================================================================
// App State with Polling Support
// ============================================================================

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub poll_states: Arc<Mutex<HashMap<String, oneshot::Sender<PollResponse>>>>,
}

impl AppState {
    pub fn new(db_path: &str) -> anyhow::Result<Self> {
        let conn = Connection::open(db_path)?;
        Ok(Self {
            db: Arc::new(Mutex::new(conn)),
            poll_states: Arc::new(Mutex::new(HashMap::new())),
        })
    }
}

fn make_poll_key(group: &str, data_id: &str) -> String {
    format!("{}:{}", group, data_id)
}

// ============================================================================
// Database Operations
// ============================================================================

pub fn init_db(conn: &Connection) -> anyhow::Result<()> {
    conn.execute(
        "CREATE TABLE IF NOT EXISTS configs (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            group_name  TEXT NOT NULL,
            data_id     TEXT NOT NULL,
            content     TEXT NOT NULL,
            version     INTEGER DEFAULT 1,
            md5         TEXT NOT NULL,
            created_at  TEXT DEFAULT (datetime('now')),
            updated_at  TEXT DEFAULT (datetime('now')),
            UNIQUE(group_name, data_id)
        )",
        [],
    )?;
    Ok(())
}

pub fn create_config(conn: &Connection, req: &CreateConfigRequest) -> anyhow::Result<Config> {
    let md5_sum = format!("{:x}", md5::compute(&req.content));

    conn.execute(
        "INSERT INTO configs (group_name, data_id, content, version, md5) VALUES (?1, ?2, ?3, 1, ?4)",
        params![req.group_name, req.data_id, req.content, md5_sum],
    )?;

    let id = conn.last_insert_rowid();
    get_config_by_id(conn, id)
}

pub fn get_config(conn: &Connection, group: &str, data_id: &str) -> anyhow::Result<Option<Config>> {
    let mut stmt = conn.prepare(
        "SELECT id, group_name, data_id, content, version, md5, created_at, updated_at
         FROM configs WHERE group_name = ?1 AND data_id = ?2",
    )?;

    let config = stmt
        .query_row(params![group, data_id], |row| {
            Ok(Config {
                id: Some(row.get(0)?),
                group_name: row.get(1)?,
                data_id: row.get(2)?,
                content: row.get(3)?,
                version: row.get(4)?,
                md5: row.get(5)?,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
            })
        })
        .optional()?;

    Ok(config)
}

fn get_config_by_id(conn: &Connection, id: i64) -> anyhow::Result<Config> {
    let mut stmt = conn.prepare(
        "SELECT id, group_name, data_id, content, version, md5, created_at, updated_at
         FROM configs WHERE id = ?1",
    )?;

    let config = stmt.query_row(params![id], |row| {
        Ok(Config {
            id: Some(row.get(0)?),
            group_name: row.get(1)?,
            data_id: row.get(2)?,
            content: row.get(3)?,
            version: row.get(4)?,
            md5: row.get(5)?,
            created_at: row.get(6)?,
            updated_at: row.get(7)?,
        })
    })?;
    Ok(config)
}

pub fn update_config(
    conn: &Connection,
    group: &str,
    data_id: &str,
    new_content: &str,
) -> anyhow::Result<Option<Config>> {
    let new_md5 = format!("{:x}", md5::compute(new_content));

    let rows = conn.execute(
        "UPDATE configs SET content = ?1, version = version + 1, md5 = ?2, updated_at = datetime('now')
         WHERE group_name = ?3 AND data_id = ?4",
        params![new_content, new_md5, group, data_id],
    )?;

    if rows > 0 {
        get_config(conn, group, data_id)
    } else {
        Ok(None)
    }
}

pub fn delete_config(conn: &Connection, group: &str, data_id: &str) -> anyhow::Result<bool> {
    let rows = conn.execute(
        "DELETE FROM configs WHERE group_name = ?1 AND data_id = ?2",
        params![group, data_id],
    )?;
    Ok(rows > 0)
}

pub fn notify_poll_states(
    poll_states: &Arc<Mutex<HashMap<String, oneshot::Sender<PollResponse>>>>,
    group: &str,
    data_id: &str,
    new_config: Config,
) {
    let key = make_poll_key(group, data_id);
    let mut states = poll_states.lock().unwrap();
    if let Some(tx) = states.remove(&key) {
        let _ = tx.send(PollResponse {
            changed: true,
            config: Some(new_config),
        });
    }
}

// ============================================================================
// HTTP Handlers
// ============================================================================

async fn create_config_handler(
    State(state): State<AppState>,
    Json(req): Json<CreateConfigRequest>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    match create_config(&conn, &req) {
        Ok(config) => (StatusCode::CREATED, Json(config)).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn get_config_handler(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> impl IntoResponse {
    let group = params.get("group").cloned().unwrap_or_default();
    let data_id = params.get("data_id").cloned().unwrap_or_default();

    let conn = state.db.lock().unwrap();

    match get_config(&conn, &group, &data_id) {
        Ok(Some(config)) => (StatusCode::OK, Json(config)).into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, "Config not found").into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn update_config_handler(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
    Json(req): Json<UpdateConfigRequest>,
) -> impl IntoResponse {
    let group = params.get("group").cloned().unwrap_or_default();
    let data_id = params.get("data_id").cloned().unwrap_or_default();
    let mut conn = state.db.lock().unwrap();

    let old_config = get_config(&conn, &group, &data_id).ok().flatten();

    match update_config(&conn, &group, &data_id, &req.content) {
        Ok(Some(new_config)) => {
            // Notify polling clients
            if old_config.is_some() {
                drop(conn);
                notify_poll_states(&state.poll_states, &group, &data_id, new_config.clone());
            }
            (StatusCode::OK, Json(new_config)).into_response()
        }
        Ok(None) => (StatusCode::NOT_FOUND, "Config not found").into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn delete_config_handler(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> impl IntoResponse {
    let group = params.get("group").cloned().unwrap_or_default();
    let data_id = params.get("data_id").cloned().unwrap_or_default();
    let conn = state.db.lock().unwrap();
    match delete_config(&conn, &group, &data_id) {
        Ok(true) => (StatusCode::NO_CONTENT, Body::empty()).into_response(),
        Ok(false) => (StatusCode::NOT_FOUND, "Config not found").into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn poll_handler(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Response {
    let group = params.get("group").cloned().unwrap_or_default();
    let data_id = params.get("data_id").cloned().unwrap_or_default();
    let version = params.get("version").and_then(|v| v.parse().ok()).unwrap_or(0);

    let key = make_poll_key(&group, &data_id);
    let current_version = version;

    // Check if config exists and version changed
    {
        let conn = state.db.lock().unwrap();
        if let Ok(Some(config)) = get_config(&conn, &group, &data_id) {
            if config.version > current_version {
                return (StatusCode::OK, Json(PollResponse {
                    changed: true,
                    config: Some(config),
                })).into_response();
            }
        }
    }

    // Create oneshot channel for this poll
    let (tx, mut rx) = oneshot::channel::<PollResponse>();

    // Register in poll states
    {
        let mut states = state.poll_states.lock().unwrap();
        states.insert(key.clone(), tx);
    }

    // Timeout after 30 seconds
    let timeout = tokio::time::sleep(std::time::Duration::from_secs(30));

    tokio::select! {
        _ = timeout => {
            let mut states = state.poll_states.lock().unwrap();
            states.remove(&key);
            (StatusCode::OK, Json(PollResponse {
                changed: false,
                config: None,
            })).into_response()
        }
        result = &mut rx => {
            let mut states = state.poll_states.lock().unwrap();
            states.remove(&key);
            match result {
                Ok(resp) => (StatusCode::OK, Json(resp)).into_response(),
                Err(_) => (StatusCode::OK, Json(PollResponse {
                    changed: false,
                    config: None,
                })).into_response(),
            }
        }
    }
}

async fn health_handler() -> impl IntoResponse {
    (StatusCode::OK, "OK").into_response()
}

async fn test_handler(Path((group, data_id)): Path<(String, String)>) -> String {
    format!("test called with group={}, data_id={}", group, data_id)
}

async fn root_handler() -> String {
    "root".to_string()
}

async fn get_config_simple() -> String {
    "get_config_simple called".to_string()
}

async fn get_all_config_handler(
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> String {
    format!("get_all_config called with params: {:?}", params)
}

// ============================================================================
// Main
// ============================================================================

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let state = AppState::new("config.db")?;
    {
        let conn = state.db.lock().unwrap();
        init_db(&conn)?;
    }

    let app = Router::new()
        .route("/", get(root_handler))
        .route("/health", get(health_handler))
        .route("/api/config", post(create_config_handler).get(get_all_config_handler))
        .route("/api/config/item", get(get_config_handler).put(update_config_handler).delete(delete_config_handler))
        .route("/api/config/poll", get(poll_handler))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await?;
    info!("Config center server listening on 0.0.0.0:8080");

    axum::serve(listener, app).await?;
    Ok(())
}