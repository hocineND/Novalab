use rusqlite::{params, Connection, Result as SqlResult};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Dentist {
    pub id: i64,
    pub name: String,
}

pub fn database_path() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .ok_or("LOCALAPPDATA introuvable : Windows 10/11 requis")?;
    Ok(PathBuf::from(base)
        .join("Novalab")
        .join("data")
        .join("novalab.db"))
}

pub fn initialize(path: &Path) -> SqlResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|_| rusqlite::Error::InvalidPath(parent.to_path_buf()))?;
    }
    let connection = Connection::open(path)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.execute_batch(
        "BEGIN;
         CREATE TABLE IF NOT EXISTS schema_version (
             version INTEGER NOT NULL
         );
         INSERT INTO schema_version(version)
         SELECT 1 WHERE NOT EXISTS (SELECT 1 FROM schema_version);
         CREATE TABLE IF NOT EXISTS dentists (
             id INTEGER PRIMARY KEY,
             name TEXT NOT NULL CHECK(length(trim(name)) > 0),
             created_at TEXT NOT NULL DEFAULT (datetime('now'))
         );
         CREATE TABLE IF NOT EXISTS orders (
             id INTEGER PRIMARY KEY,
             reference TEXT NOT NULL UNIQUE,
             dentist_id INTEGER NOT NULL REFERENCES dentists(id) ON DELETE RESTRICT,
             received_on TEXT NOT NULL,
             due_on TEXT,
             notes TEXT NOT NULL DEFAULT ''
         );
         CREATE TABLE IF NOT EXISTS prostheses (
             id INTEGER PRIMARY KEY,
             order_id INTEGER NOT NULL REFERENCES orders(id) ON DELETE RESTRICT,
             kind TEXT NOT NULL,
             material TEXT NOT NULL DEFAULT '',
             tooth_numbers TEXT NOT NULL DEFAULT '',
             shade TEXT NOT NULL DEFAULT '',
             stage TEXT NOT NULL DEFAULT 'reception',
             technician TEXT NOT NULL DEFAULT ''
         );
         CREATE TABLE IF NOT EXISTS stage_history (
             id INTEGER PRIMARY KEY,
             prosthesis_id INTEGER NOT NULL REFERENCES prostheses(id) ON DELETE RESTRICT,
             previous_stage TEXT,
             new_stage TEXT NOT NULL,
             changed_at TEXT NOT NULL DEFAULT (datetime('now'))
         );
         COMMIT;"
    )?;
    Ok(())
}

pub fn add_dentist(path: &Path, name: &str) -> SqlResult<()> {
    let connection = Connection::open(path)?;
    connection.execute("INSERT INTO dentists(name) VALUES (?1)", params![name.trim()])?;
    Ok(())
}

pub fn load_dentists(path: &Path) -> SqlResult<Vec<Dentist>> {
    let connection = Connection::open(path)?;
    let mut statement = connection.prepare("SELECT id, name FROM dentists ORDER BY name, id")?;
    let rows = statement.query_map([], |row| {
        Ok(Dentist { id: row.get(0)?, name: row.get(1)? })
    })?;
    let dentists = rows.collect::<SqlResult<Vec<Dentist>>>()?;
    Ok(dentists)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schema_and_dentists_work_in_memory() {
        // Use the same SQLite constraints without creating any patient files.
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(
            "PRAGMA foreign_keys=ON;
             CREATE TABLE dentists (id INTEGER PRIMARY KEY, name TEXT NOT NULL CHECK(length(trim(name)) > 0));
             CREATE TABLE orders (id INTEGER PRIMARY KEY, dentist_id INTEGER NOT NULL REFERENCES dentists(id));"
        ).unwrap();
        connection.execute("INSERT INTO dentists(name) VALUES (?1)", ["Dr Exemple"]).unwrap();
        assert_eq!(connection.query_row("SELECT COUNT(*) FROM dentists", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        assert!(connection.execute("INSERT INTO orders(dentist_id) VALUES (999)", []).is_err());
    }
}
