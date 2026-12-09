use rusqlite::{params,Result as SqlResult};
use std::path::Path;
use super::open;

#[derive(Debug, Clone)]
pub struct Dentist {
    pub id: i64,
    pub active:bool,
    pub name: String,
    pub title:String,
    pub first_name:String,pub last_name:String,pub practice:String,pub email:String,pub phone:String,
}

pub fn add_dentist(path: &Path, name: &str) -> SqlResult<()> {
    let connection = open(path)?;
    connection.execute("INSERT INTO dentists(name) VALUES (?1)", params![name.trim()])?;
    Ok(())
}

pub fn load_dentists(path: &Path) -> SqlResult<Vec<Dentist>> {
    let connection = open(path)?;
    let mut statement = connection.prepare("SELECT id, name, first_name,last_name,practice,email,phone,active,title FROM dentists ORDER BY name, id")?;
    let rows = statement.query_map([], |row| {
        Ok(Dentist { id: row.get(0)?, name: row.get(1)?,first_name:row.get(2)?,last_name:row.get(3)?,practice:row.get(4)?,email:row.get(5)?,phone:row.get(6)?,active:row.get(7)?,title:row.get(8)? })
    })?;
    let dentists = rows.collect::<SqlResult<Vec<Dentist>>>()?;
    Ok(dentists)
}



pub fn save_dentist(path:&Path,id:Option<i64>,last:&str,first:&str,practice:&str,email:&str,phone:&str)->SqlResult<()>{
    save_titled_dentist(path,id,"",last,first,practice,email,phone)
}
pub fn save_titled_dentist(path:&Path,id:Option<i64>,title:&str,last:&str,first:&str,practice:&str,email:&str,phone:&str)->SqlResult<()>{
    if !["","Dr","Pr","M.","Mme"].contains(&title){return Err(rusqlite::Error::InvalidQuery);}
    let fields=[last.trim(),first.trim(),practice.trim(),email.trim(),phone.trim()];
    if fields[0].is_empty()||fields.iter().any(|s|s.chars().count()>250||s.chars().any(char::is_control)){return Err(rusqlite::Error::InvalidQuery);}
    let name=display_name(title,fields[0],fields[1]);
    let c=open(path)?;
    if let Some(id)=id{
        if c.execute("UPDATE dentists SET name=?1,last_name=?2,first_name=?3,practice=?4,email=?5,phone=?6,title=?7 WHERE id=?8",params![name,fields[0],fields[1],fields[2],fields[3],fields[4],title,id])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    }else{
        c.execute("INSERT INTO dentists(name,last_name,first_name,practice,email,phone,title) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![name,fields[0],fields[1],fields[2],fields[3],fields[4],title])?;
    }
    Ok(())
}

// Stored display name is the common source for live orders, client accounts
// and future document snapshots. Existing invoice snapshots are untouched.
fn display_name(title:&str,last:&str,first:&str)->String{
    [title,last.trim(),first.trim()].into_iter().filter(|s|!s.is_empty()).collect::<Vec<_>>().join(" ")
}
#[cfg(test)]
mod title_tests{
    use super::*;
    #[test]fn title_is_separate_and_optional(){
        assert_eq!(display_name("Dr","Durand","Camille"),"Dr Durand Camille");
        assert_eq!(display_name("Pr","Dupont",""),"Pr Dupont");
        assert_eq!(display_name("","Martin","Alex"),"Martin Alex");
        assert_eq!(display_name("M.","Martin","Alex"),"M. Martin Alex");
        assert_eq!(display_name("Mme","Martin","Alex"),"Mme Martin Alex");
    }
}
