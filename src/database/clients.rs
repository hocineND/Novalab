use rusqlite::{params,Result as SqlResult};
use std::path::Path;
use super::open;

#[derive(Debug, Clone)]
pub struct Dentist {
    pub id: i64,
    pub name: String,
}

pub fn add_dentist(path: &Path, name: &str) -> SqlResult<()> {
    let connection = open(path)?;
    connection.execute("INSERT INTO dentists(name) VALUES (?1)", params![name.trim()])?;
    Ok(())
}

pub fn load_dentists(path: &Path) -> SqlResult<Vec<Dentist>> {
    let connection = open(path)?;
    let mut statement = connection.prepare("SELECT id, name FROM dentists ORDER BY name, id")?;
    let rows = statement.query_map([], |row| {
        Ok(Dentist { id: row.get(0)?, name: row.get(1)? })
    })?;
    let dentists = rows.collect::<SqlResult<Vec<Dentist>>>()?;
    Ok(dentists)
}


