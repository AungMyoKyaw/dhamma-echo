use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use dhamma_i18n::Locale;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

pub const TAURI_IDENTIFIER: &str = "com.aungmyokyaw.dhammaecho";

#[derive(Debug, Error)]
pub enum StateError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, StateError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    #[default]
    Off,
    One,
    All,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::One,
            Self::One => Self::All,
            Self::All => Self::Off,
        }
    }
}

fn default_volume() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsState {
    pub playback_rate: f32,
    pub browse_limit: i64,
    pub theme: ThemePreference,
    pub locale: Locale,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub repeat_mode: RepeatMode,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            playback_rate: 1.0,
            browse_limit: 100,
            theme: ThemePreference::System,
            locale: Locale::EnUs,
            volume: 1.0,
            muted: false,
            repeat_mode: RepeatMode::Off,
        }
    }
}

impl SettingsState {
    pub fn sanitize(&mut self) {
        const VALID_RATES: [f32; 6] = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
        if !VALID_RATES
            .iter()
            .any(|r| (*r - self.playback_rate).abs() < 0.01)
        {
            self.playback_rate = 1.0;
        }
        self.browse_limit = match self.browse_limit {
            25 | 50 | 100 | 200 => self.browse_limit,
            _ => 100,
        };
        if !self.volume.is_finite() {
            self.volume = 1.0;
        }
        self.volume = self.volume.clamp(0.0, 1.0);
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UiState {
    pub sidebar_collapsed: bool,
    pub current_talk_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub talk_id: i64,
    pub played_at: i64,
}

#[derive(Debug, Clone, Default)]
pub struct MigrationSources {
    pub tauri_app_data_dir: Option<PathBuf>,
}

pub struct UserStateStore {
    conn: Connection,
}

impl UserStateStore {
    pub fn open(path: &Path, sources: &MigrationSources) -> Result<Self> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS favorites (talk_id INTEGER PRIMARY KEY, added_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS history (talk_id INTEGER PRIMARY KEY, played_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS resume (talk_id INTEGER PRIMARY KEY, position REAL NOT NULL, duration REAL NOT NULL DEFAULT 0, updated_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS downloads (talk_id INTEGER PRIMARY KEY, path TEXT NOT NULL, created_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS queue (position INTEGER PRIMARY KEY, talk_id INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS migrations (source TEXT PRIMARY KEY, imported_at INTEGER NOT NULL);",
        )?;
        let store = Self { conn };
        store.migrate_tauri_readonly(sources)?;
        store.prune_missing_downloads()?;
        Ok(store)
    }

    fn is_migrated(&self, source: &str) -> Result<bool> {
        let found: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM migrations WHERE source = ?1",
                [source],
                |r| r.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }

    fn mark_migrated(&self, source: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO migrations (source, imported_at) VALUES (?1, ?2)",
            params![source, now_millis()],
        )?;
        Ok(())
    }

    /// Strictly read-only snapshot migration from legacy Tauri user.db (never touches source WAL/SHM).
    fn migrate_tauri_readonly(&self, sources: &MigrationSources) -> Result<()> {
        let Some(dir) = &sources.tauri_app_data_dir else {
            return Ok(());
        };
        let user_db = dir.join("user.db");
        if self.is_migrated("tauri_user_db")? || !user_db.is_file() {
            return Ok(());
        }
        if let Ok((snap_conn, _guard)) = open_sqlite_snapshot_ro(&user_db) {
            if let Ok(mut stmt) = snap_conn.prepare("SELECT key, value FROM kv")
                && let Ok(rows) =
                    stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            {
                for row in rows.flatten() {
                    if row.0 == "favorites"
                        && let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&row.1)
                    {
                        for id in arr.iter().filter_map(Value::as_i64) {
                            let _ = self.add_favorite(id);
                        }
                    }
                }
            }
            let _ = self.mark_migrated("tauri_user_db");
        }
        Ok(())
    }

    pub fn load_settings(&self) -> Result<SettingsState> {
        let raw: Option<String> = self
            .conn
            .query_row("SELECT value FROM kv WHERE key = 'settings'", [], |r| {
                r.get(0)
            })
            .optional()?;
        let mut settings: SettingsState = raw
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        settings.sanitize();
        Ok(settings)
    }

    pub fn save_settings(&self, settings: &SettingsState) -> Result<()> {
        let mut clean = settings.clone();
        clean.sanitize();
        let json = serde_json::to_string(&clean).unwrap_or_default();
        self.conn.execute(
            "INSERT OR REPLACE INTO kv (key, value) VALUES ('settings', ?1)",
            [json],
        )?;
        Ok(())
    }

    pub fn load_ui_state(&self) -> Result<UiState> {
        let raw: Option<String> = self
            .conn
            .query_row("SELECT value FROM kv WHERE key = 'ui_state'", [], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(raw
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    pub fn save_ui_state(&self, ui: &UiState) -> Result<()> {
        let json = serde_json::to_string(ui).unwrap_or_default();
        self.conn.execute(
            "INSERT OR REPLACE INTO kv (key, value) VALUES ('ui_state', ?1)",
            [json],
        )?;
        Ok(())
    }

    pub fn load_favorites(&self) -> Result<HashSet<i64>> {
        let mut stmt = self.conn.prepare("SELECT talk_id FROM favorites")?;
        let ids = stmt
            .query_map([], |r| r.get::<_, i64>(0))?
            .collect::<rusqlite::Result<HashSet<_>>>()?;
        Ok(ids)
    }

    pub fn add_favorite(&self, talk_id: i64) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO favorites (talk_id, added_at) VALUES (?1, ?2)",
            params![talk_id, now_millis()],
        )?;
        Ok(())
    }

    pub fn remove_favorite(&self, talk_id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM favorites WHERE talk_id = ?1", [talk_id])?;
        Ok(())
    }

    pub fn load_history(&self) -> Result<Vec<HistoryEntry>> {
        let mut stmt = self
            .conn
            .prepare("SELECT talk_id, played_at FROM history ORDER BY played_at DESC LIMIT 100")?;
        let rows = stmt
            .query_map([], |r| {
                Ok(HistoryEntry {
                    talk_id: r.get(0)?,
                    played_at: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn clear_history(&self) -> Result<()> {
        self.conn.execute("DELETE FROM history", [])?;
        Ok(())
    }

    pub fn record_history(&self, talk_id: i64) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO history (talk_id, played_at) VALUES (?1, ?2)",
            params![talk_id, now_millis()],
        )?;
        self.conn.execute(
            "DELETE FROM history WHERE talk_id NOT IN (SELECT talk_id FROM history ORDER BY played_at DESC LIMIT 100)",
            [],
        )?;
        Ok(())
    }

    pub fn load_resume_map(&self) -> Result<HashMap<i64, (f64, f64)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT talk_id, position, duration FROM resume")?;
        let mut map = HashMap::new();
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, f64>(1)?,
                r.get::<_, f64>(2)?,
            ))
        })? {
            let (id, pos, dur) = row?;
            map.insert(id, (pos.max(0.0), dur.max(0.0)));
        }
        Ok(map)
    }

    pub fn save_resume(&self, talk_id: i64, position: f64, duration: f64) -> Result<()> {
        let pos = if position.is_finite() {
            position.max(0.0)
        } else {
            0.0
        };
        let dur = if duration.is_finite() {
            duration.max(0.0)
        } else {
            0.0
        };
        self.conn.execute(
            "INSERT INTO resume (talk_id, position, duration, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(talk_id) DO UPDATE SET
                position = excluded.position,
                duration = CASE WHEN excluded.duration > 0 THEN excluded.duration ELSE resume.duration END,
                updated_at = excluded.updated_at",
            params![talk_id, pos, dur, now_millis()],
        )?;
        Ok(())
    }

    pub fn load_downloads(&self) -> Result<HashMap<i64, PathBuf>> {
        let mut stmt = self
            .conn
            .prepare("SELECT talk_id, path FROM downloads ORDER BY created_at DESC")?;
        let mut map = HashMap::new();
        for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, path) = row?;
            let pb = PathBuf::from(path);
            if pb.is_file() {
                map.insert(id, pb);
            }
        }
        Ok(map)
    }

    pub fn record_download(&self, talk_id: i64, path: &Path) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO downloads (talk_id, path, created_at) VALUES (?1, ?2, ?3)",
            params![talk_id, path.to_string_lossy().as_ref(), now_millis()],
        )?;
        Ok(())
    }

    pub fn remove_download(&self, talk_id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM downloads WHERE talk_id = ?1", [talk_id])?;
        Ok(())
    }

    fn prune_missing_downloads(&self) -> Result<()> {
        let mut stmt = self.conn.prepare("SELECT talk_id, path FROM downloads")?;
        let missing: Vec<i64> = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .filter_map(|r| {
                let (id, p) = r.ok()?;
                (!Path::new(&p).is_file()).then_some(id)
            })
            .collect();
        for id in missing {
            self.remove_download(id)?;
        }
        Ok(())
    }

    pub fn load_queue_ids(&self) -> Result<Vec<i64>> {
        let mut stmt = self
            .conn
            .prepare("SELECT talk_id FROM queue ORDER BY position ASC")?;
        Ok(stmt
            .query_map([], |r| r.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn save_queue_ids(&mut self, ids: &[i64]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM queue", [])?;
        {
            let mut stmt = tx.prepare("INSERT INTO queue (position, talk_id) VALUES (?1, ?2)")?;
            for (idx, id) in ids.iter().enumerate() {
                stmt.execute(params![idx as i64, *id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

struct SnapshotGuard(PathBuf);
impl Drop for SnapshotGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn open_sqlite_snapshot_ro(path: &Path) -> Result<(Connection, SnapshotGuard)> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let id = SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("dhamma-echo-mig-{}-{id}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let dst = dir.join("snapshot.sqlite");
    fs::copy(path, &dst)?;
    let wal = PathBuf::from(format!("{}-wal", path.to_string_lossy()));
    if wal.is_file() {
        let _ = fs::copy(&wal, dir.join("snapshot.sqlite-wal"));
    }
    let conn = Connection::open_with_flags(&dst, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    conn.execute_batch("PRAGMA query_only = true;")?;
    Ok((conn, SnapshotGuard(dir)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_favorites_history_resume_queue_and_settings() {
        let dir = std::env::temp_dir().join(format!("dhamma-state-test-{}", now_millis()));
        let db = dir.join("state.sqlite");
        let mut store = UserStateStore::open(&db, &MigrationSources::default()).expect("open");
        store.add_favorite(42).unwrap();
        assert!(store.load_favorites().unwrap().contains(&42));
        store.record_history(42).unwrap();
        assert_eq!(store.load_history().unwrap()[0].talk_id, 42);
        store.save_resume(42, 123.5, 600.0).unwrap();
        assert_eq!(
            store.load_resume_map().unwrap().get(&42),
            Some(&(123.5, 600.0))
        );
        store.save_queue_ids(&[10, 20, 30]).unwrap();
        assert_eq!(store.load_queue_ids().unwrap(), vec![10, 20, 30]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrates_legacy_tauri_user_db_readonly() {
        let dir = std::env::temp_dir().join(format!("dhamma-mig-test-{}", now_millis()));
        let legacy_dir = dir.join("legacy");
        fs::create_dir_all(&legacy_dir).unwrap();
        let legacy_db = legacy_dir.join("user.db");
        {
            let conn = Connection::open(&legacy_db).unwrap();
            conn.execute_batch(
                "CREATE TABLE kv (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO kv VALUES ('favorites', '[101, 202]');",
            )
            .unwrap();
        }
        let mtime_before = fs::metadata(&legacy_db).unwrap().modified().unwrap();
        let new_db = dir.join("state.sqlite");
        let store = UserStateStore::open(
            &new_db,
            &MigrationSources {
                tauri_app_data_dir: Some(legacy_dir),
            },
        )
        .unwrap();
        let favs = store.load_favorites().unwrap();
        assert!(favs.contains(&101) && favs.contains(&202));
        let mtime_after = fs::metadata(&legacy_db).unwrap().modified().unwrap();
        assert_eq!(mtime_before, mtime_after);
        let _ = fs::remove_dir_all(&dir);
    }
}
