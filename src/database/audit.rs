use rusqlite::{params,Result as SqlResult};
use std::path::Path;
use super::open;

pub fn audit(path:&Path,actor:&str,action:&str,target:&str)->SqlResult<()> {
    open(path)?.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,?2,?3)",params![actor,action,target])?;
    Ok(())
}
pub fn audit_entries(path:&Path)->SqlResult<Vec<String>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT datetime(changed_at,'localtime')||' | '||actor||' | '||action||' | '||target FROM audit_log ORDER BY id DESC LIMIT 200")?;
    let rows=s.query_map([],|r|r.get(0))?;
    let result=rows.collect();result
}
pub fn daily_backup_enabled(path:&Path)->SqlResult<bool>{
    open(path)?.query_row("SELECT COALESCE((SELECT value='1' FROM preferences WHERE key='daily_backup'),1)",[],|r|r.get(0))
}
pub fn set_daily_backup(path:&Path,enabled:bool)->SqlResult<()>{
    open(path)?.execute("INSERT INTO preferences(key,value) VALUES('daily_backup',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[if enabled{"1"}else{"0"}])?;
    Ok(())
}
