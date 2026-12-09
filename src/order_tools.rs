use std::path::Path;
pub fn today(db:&Path)->rusqlite::Result<String>{crate::database::open(db)?.query_row("SELECT strftime('%d/%m/%Y','now','localtime')",[],|r|r.get(0))}
pub fn display_date(s:&str)->String{if s.len()==10&&crate::date_valid(s){format!("{}/{}/{}",&s[8..10],&s[5..7],&s[0..4])}else{s.into()}}
pub fn iso_date(s:&str)->Option<String>{
    let s=s.trim();if s.is_empty(){return Some(String::new());}
    let b=s.as_bytes();if b.len()!=10||b[2]!=b'/'||b[5]!=b'/'||!b.iter().enumerate().all(|(i,c)|i==2||i==5||c.is_ascii_digit()){return None;}
    let iso=format!("{}-{}-{}",&s[6..10],&s[3..5],&s[..2]);crate::date_valid(&iso).then_some(iso)
}
/// Empty date means the current local day at the time of saving.
pub fn date_or_today(db:&Path,value:&str)->rusqlite::Result<String>{
    if value.trim().is_empty(){return iso_date(&today(db)?).filter(|d|!d.is_empty()).ok_or(rusqlite::Error::InvalidQuery);}
    iso_date(value).filter(|d|!d.is_empty()).ok_or(rusqlite::Error::InvalidQuery)
}
pub fn reference(db:&Path)->rusqlite::Result<String>{
    let c=crate::database::open(db)?;
    let year:String=c.query_row("SELECT strftime('%Y','now','localtime')",[],|r|r.get(0))?;
    let mut n:i64=c.query_row("SELECT COALESCE(MAX(id),0)+1 FROM orders",[],|r|r.get(0))?;
    loop{let reference=format!("NOV-{year}-{n:06}");let exists:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE reference=?1)",[&reference],|r|r.get(0))?;if !exists{return Ok(reference);}n=n.checked_add(1).ok_or(rusqlite::Error::InvalidQuery)?;}
}
#[cfg(test)]mod tests{#[test]fn french_dates(){assert_eq!(super::iso_date("29/02/2024").as_deref(),Some("2024-02-29"));assert!(super::iso_date("29/02/2025").is_none());assert_eq!(super::display_date("2026-12-08"),"08/12/2026");}}

#[cfg(test)]mod dynamic_date_tests{use super::*;#[test]fn defaults_are_resolved_at_use(){let path=Path::new(":memory:");assert_eq!(date_or_today(path,"").unwrap(),iso_date(&today(path).unwrap()).unwrap());assert_eq!(date_or_today(path,"02/01/2027").unwrap(),"2027-01-02");assert!(date_or_today(path,"31/02/2027").is_err());}}
