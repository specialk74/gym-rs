//! SQLite access (server only).

use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};

use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Result, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::model::{Bar, Data, Plan, Plates, Profile, Session, SetRecord, default_bars};

const SCHEMA: &str = "
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS profiles (
	id INTEGER PRIMARY KEY AUTOINCREMENT,
	name TEXT UNIQUE NOT NULL,
	plan TEXT NOT NULL -- JSON: the routine of this person
);
-- shared by everybody: the plates (JSON)
CREATE TABLE IF NOT EXISTS settings (
	key TEXT PRIMARY KEY,
	json TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS sessions (
	id TEXT PRIMARY KEY,
	profile INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
	started_at INTEGER NOT NULL,
	ended_at INTEGER NOT NULL,
	workout TEXT NOT NULL,
	light BOOLEAN NOT NULL,
	feel TEXT NOT NULL DEFAULT '[]' -- JSON: how the exercises felt
);
CREATE INDEX IF NOT EXISTS sessions_profile ON sessions (profile, started_at);
CREATE TABLE IF NOT EXISTS sets (
	session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
	position INTEGER NOT NULL,
	exercise TEXT NOT NULL,
	ramp BOOLEAN NOT NULL, -- warm-up set
	target_reps INTEGER NOT NULL,
	target_load INTEGER NOT NULL, -- grams: each side of a barbell, each dumbbell, extra on the body
	load INTEGER NOT NULL,
	reps INTEGER, -- NULL: not done
	rest INTEGER NOT NULL, -- seconds of pause after it
	at INTEGER, -- Unix time it was recorded; NULL: not done, or before this was kept
	PRIMARY KEY (session_id, position)
);
";

static DB: OnceLock<Mutex<Connection>> = OnceLock::new();

/// Opens (creating it if needed) `gym.db` in `dir`.
pub fn init(dir: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    let conn = Connection::open(dir.join("gym.db"))?;
    conn.execute_batch(SCHEMA)?;
    migrate(&conn)?;
    DB.set(Mutex::new(conn)).map_err(|_| anyhow::anyhow!("database already open"))
}

/// Brings a database made by an older version up to date.
fn migrate(conn: &Connection) -> Result<()> {
    let has_at: bool =
        conn.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('sets') WHERE name = 'at')", [], |r| r.get(0))?;
    if !has_at {
        conn.execute("ALTER TABLE sets ADD COLUMN at INTEGER", [])?;
    }
    Ok(())
}

/// Runs `f` on the database.
pub fn with<T>(f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
    let db = DB.get().expect("db::init is called at startup");
    let result = f(&mut db.lock().unwrap_or_else(PoisonError::into_inner));
    if let Err(e) = &result {
        eprintln!("database: {e}");
    }
    result
}

fn to_json(value: &impl Serialize) -> Result<String> {
    serde_json::to_string(value).map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))
}

fn from_json<T: DeserializeOwned>(text: &str) -> Result<T> {
    serde_json::from_str(text)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, Type::Text, e.into()))
}

/// A setting shared by everybody; `None` if never saved.
fn setting<T: DeserializeOwned>(conn: &Connection, key: &str) -> Result<Option<T>> {
    let json: Option<String> =
        conn.query_row("SELECT json FROM settings WHERE key = ?", [key], |r| r.get(0)).optional()?;
    Ok(json.and_then(|j| from_json(&j).ok()))
}

/// The plates of the house.
fn plates(conn: &Connection) -> Result<Vec<Plates>> {
    Ok(setting(conn, "plates")?.unwrap_or_else(|| Plan::initial().plates))
}

/// The barbells of the house.
fn bars(conn: &Connection) -> Result<Vec<Bar>> {
    Ok(setting(conn, "bars")?.unwrap_or_else(default_bars))
}

/// What `profile` sees; with a profile not there (0: none chosen), only the names.
pub fn load(conn: &mut Connection, profile: i64) -> Result<Data> {
    let profiles = conn
        .prepare("SELECT id, name FROM profiles ORDER BY id")?
        .query_map([], |r| Ok(Profile { id: r.get(0)?, name: r.get(1)? }))?
        .collect::<Result<Vec<_>>>()?;
    let plan: Option<String> =
        conn.query_row("SELECT plan FROM profiles WHERE id = ?", [profile], |r| r.get(0)).optional()?;
    let profile = if plan.is_some() { profile } else { 0 };
    // a routine saved by an older version is replaced by the current one
    let mut plan = plan.and_then(|json| from_json(&json).ok()).unwrap_or_else(Plan::initial);
    plan.plates = plates(conn)?;
    plan.bars = bars(conn)?;
    plan.untangle();

    let mut stmt = conn.prepare(
        "SELECT id, workout, started_at, ended_at, light, feel FROM sessions
         WHERE profile = ? ORDER BY started_at DESC",
    )?;
    let mut sessions = stmt
        .query_map([profile], |r| {
            Ok(Session {
                id: r.get(0)?,
                profile,
                workout: r.get(1)?,
                started_at: r.get(2)?,
                ended_at: r.get(3)?,
                light: r.get(4)?,
                sets: vec![],
                feel: from_json(&r.get::<_, String>(5)?)?,
            })
        })?
        .collect::<Result<Vec<_>>>()?;
    let mut stmt = conn.prepare(
        "SELECT exercise, ramp, target_reps, target_load, load, reps, rest, at
         FROM sets WHERE session_id = ? ORDER BY position",
    )?;
    for session in &mut sessions {
        session.sets = stmt
            .query_map([&session.id], |r| {
                Ok(SetRecord {
                    exercise: r.get(0)?,
                    ramp: r.get(1)?,
                    target_reps: r.get(2)?,
                    target_load: r.get(3)?,
                    load: r.get(4)?,
                    reps: r.get(5)?,
                    rest: r.get(6)?,
                    at: r.get(7)?,
                })
            })?
            .collect::<Result<_>>()?;
    }
    Ok(Data { profiles, profile, plan, sessions })
}

/// Adds a person starting from `template`; `None` if the name is already used.
pub fn create_profile(conn: &mut Connection, name: &str, template: &str) -> Result<Option<i64>> {
    let taken: bool =
        conn.query_row("SELECT EXISTS(SELECT 1 FROM profiles WHERE name = ? COLLATE NOCASE)", [name], |r| r.get(0))?;
    if taken {
        return Ok(None);
    }
    conn.execute(
        "INSERT INTO profiles (name, plan) VALUES (?, ?)",
        params![name, to_json(&Plan::template(template))?],
    )?;
    Ok(Some(conn.last_insert_rowid()))
}

/// Saves the routine of `profile`, and plates and barbells for everybody.
pub fn save_plan(conn: &mut Connection, profile: i64, plan: &Plan) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("UPDATE profiles SET plan = ? WHERE id = ?", params![to_json(plan)?, profile])?;
    tx.execute(
        "INSERT OR REPLACE INTO settings (key, json) VALUES ('plates', ?)",
        [to_json(&plan.plates)?],
    )?;
    tx.execute("INSERT OR REPLACE INTO settings (key, json) VALUES ('bars', ?)", [to_json(&plan.bars)?])?;
    tx.commit()
}

pub fn save_session(conn: &mut Connection, s: &Session) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM sessions WHERE id = ?", [&s.id])?;
    tx.execute(
        "INSERT INTO sessions (id, profile, workout, started_at, ended_at, light, feel)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        params![s.id, s.profile, s.workout, s.started_at, s.ended_at, s.light, to_json(&s.feel)?],
    )?;
    for (i, set) in s.sets.iter().enumerate() {
        tx.execute(
            "INSERT INTO sets (session_id, position, exercise, ramp, target_reps, target_load, load, reps, rest, at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                s.id,
                i as i64,
                set.exercise,
                set.ramp,
                set.target_reps,
                set.target_load,
                set.load,
                set.reps,
                set.rest,
                set.at
            ],
        )?;
    }
    tx.commit()
}

pub fn delete_session(conn: &mut Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM sessions WHERE id = ?", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Feel, Rating};

    #[test]
    fn profiles_sessions_plates() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        let none = load(&mut conn, 0).unwrap();
        assert_eq!((none.profile, none.profiles.len(), none.sessions.len()), (0, 0, 0));

        let marco = create_profile(&mut conn, "Marco", "adulto").unwrap().unwrap();
        let luca = create_profile(&mut conn, "Luca", "ragazzi").unwrap().unwrap();
        assert_eq!(create_profile(&mut conn, "marco", "adulto").unwrap(), None);
        assert_eq!(load(&mut conn, luca).unwrap().plan, Plan::template("ragazzi"));

        let mut plan = Plan::initial();
        let mut sets = plan.records(1);
        sets[0].reps = Some(5);
        let feel = vec![Feel { exercise: "deadlift".into(), rating: Rating::Hard }];
        let session = Session {
            id: "a".into(), profile: marco, workout: "B".into(), started_at: 10, ended_at: 20, light: true, sets, feel,
        };
        save_session(&mut conn, &session).unwrap();
        save_session(&mut conn, &session).unwrap();
        plan.rotate_after = 4;
        plan.plates.push(Plates::new(500, 2));
        plan.bars[1].sleeve = 90;
        save_plan(&mut conn, marco, &plan).unwrap();

        let data = load(&mut conn, marco).unwrap();
        assert_eq!((data.profile, data.plan.clone(), data.sessions), (marco, plan.clone(), vec![session]));
        assert_eq!(data.profiles.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Marco", "Luca"]);
        // the plates are everybody's, the sessions not
        let data = load(&mut conn, luca).unwrap();
        assert_eq!((&data.plan.plates, &data.plan.bars), (&plan.plates, &plan.bars));
        assert!(data.sessions.is_empty());

        // a routine of an older version
        conn.execute("UPDATE profiles SET plan = '{\"rounds\": []}'", []).unwrap();
        assert_eq!(load(&mut conn, marco).unwrap().plan.workouts, Plan::initial().workouts);

        delete_session(&mut conn, "a").unwrap();
        assert!(load(&mut conn, marco).unwrap().sessions.is_empty());
        let left: i64 = conn.query_row("SELECT COUNT(*) FROM sets", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 0);
    }
}
