use rusqlite::{params,Result as SqlResult};
use std::path::Path;
use super::open;

#[derive(Debug, Clone)]
pub struct Dentist {
    pub id: i64,
    pub active:bool,
    pub name: String,
    pub first_name:String,pub last_name:String,pub practice:String,pub email:String,pub phone:String,
}

pub fn add_dentist(path: &Path, name: &str) -> SqlResult<()> {
    let connection = open(path)?;
    connection.execute("INSERT INTO dentists(name) VALUES (?1)", params![name.trim()])?;
    Ok(())
}

pub fn load_dentists(path: &Path) -> SqlResult<Vec<Dentist>> {
    let connection = open(path)?;
    let mut statement = connection.prepare("SELECT id, name, first_name,last_name,practice,email,phone,active FROM dentists ORDER BY name, id")?;
    let rows = statement.query_map([], |row| {
        Ok(Dentist { id: row.get(0)?, name: row.get(1)?,first_name:row.get(2)?,last_name:row.get(3)?,practice:row.get(4)?,email:row.get(5)?,phone:row.get(6)?,active:row.get(7)? })
    })?;
    let dentists = rows.collect::<SqlResult<Vec<Dentist>>>()?;
    Ok(dentists)
}



pub fn save_dentist(path:&Path,id:Option<i64>,last:&str,first:&str,practice:&str,email:&str,phone:&str)->SqlResult<()>{
    let fields=[last.trim(),first.trim(),practice.trim(),email.trim(),phone.trim()];
    if fields[0].is_empty()||fields.iter().any(|s|s.chars().count()>250||s.chars().any(char::is_control)){return Err(rusqlite::Error::InvalidQuery);}
    let name=format!("{} {}",fields[0],fields[1]).trim().to_string();
    let c=open(path)?;
    if let Some(id)=id{
        if c.execute("UPDATE dentists SET name=?1,last_name=?2,first_name=?3,practice=?4,email=?5,phone=?6 WHERE id=?7",params![name,fields[0],fields[1],fields[2],fields[3],fields[4],id])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    }else{
        c.execute("INSERT INTO dentists(name,last_name,first_name,practice,email,phone) VALUES(?1,?2,?3,?4,?5,?6)",params![name,fields[0],fields[1],fields[2],fields[3],fields[4]])?;
    }
    Ok(())
}
