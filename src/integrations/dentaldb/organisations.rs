//! Organisation extraction for the observed V3 candidate schema.
//! Explicit pages, no local writes. Contact details must never be logged.
use super::{Snapshot,Error,ExternalKey,EntityKey};
use rusqlite::{Row,types::ValueRef,params};
const MAX_PAGE:usize=250;
const MAX_TEXT:usize=4096;

pub struct Page<T,C>{
    pub rows:Vec<T>,
    pub next:Option<C>,
}
pub struct Laboratory{
    pub key:ExternalKey,
    pub name:Option<String>,
    pub language:Option<String>,
    pub country:Option<String>,
    pub city:Option<String>,
    pub postal_code:Option<String>,
    pub street:Option<String>,
}
pub struct Practice{
    pub key:ExternalKey,
    pub laboratory:ExternalKey,
    pub name:Option<String>,
    pub language:Option<String>,
    pub country:Option<String>,
    pub city:Option<String>,
    pub postal_code:Option<String>,
    pub street:Option<String>,
    pub email:Option<String>,
    pub laboratory_exists:bool,
}
pub(super) fn text(row:&Row<'_>,column:usize)->Result<Option<String>,Error>{
    match row.get_ref(column).map_err(|_|Error::Query)?{
        ValueRef::Null=>Ok(None),
        ValueRef::Text(b) if b.len()<=MAX_TEXT=>{
            let value=std::str::from_utf8(b).map_err(|_|Error::InvalidRecord)?;
            if value.contains('\0'){return Err(Error::InvalidRecord);}
            Ok(Some(value.to_owned()))
        },
        _=>Err(Error::InvalidRecord),
    }
}
pub(super) fn key(row:&Row<'_>,column:usize)->Result<i64,Error>{
    row.get(column).map_err(|_|Error::InvalidRecord)
}
pub(super) fn limit(size:usize)->Result<i64,Error>{
    if size==0||size>MAX_PAGE{return Err(Error::InvalidPage);}
    Ok(size as i64+1)
}
impl Snapshot{
    /// Keyset pagination within this same read transaction. No arbitrary OFFSET.
    /// Invalid types/oversized fields fail the whole page, never silently skip.
    pub fn laboratories(&self,after:Option<i64>,size:usize)->Result<Page<Laboratory,i64>,Error>{
        let limit=limit(size)?;
        let mut stmt=self.conn.prepare("SELECT id,name,language,country,city,zip,street FROM main.laboratories WHERE (?1 IS NULL OR id>?1) ORDER BY id LIMIT ?2").map_err(|_|Error::Query)?;
        let mut query=stmt.query(params![after,limit]).map_err(|_|Error::Query)?;
        let mut rows=Vec::new();let mut last=None;let mut next=None;
        while let Some(row)=query.next().map_err(|_|Error::Query)?{
            if rows.len()==size{next=last;break;}
            let id=key(row,0)?;
            rows.push(Laboratory{key:ExternalKey{source:self.identity,entity:EntityKey::Laboratory(id)},name:text(row,1)?,language:text(row,2)?,country:text(row,3)?,city:text(row,4)?,postal_code:text(row,5)?,street:text(row,6)?});
            last=Some(id);
        }
        Ok(Page{rows,next})
    }
    pub fn practices(&self,after:Option<(i64,i64)>,size:usize)->Result<Page<Practice,(i64,i64)>,Error>{
        let limit=limit(size)?;
        let (lab,practice)=match after{Some((l,p))=>(Some(l),Some(p)),None=>(None,None)};
        let mut stmt=self.conn.prepare("SELECT c.lab_id,c.practice_id,c.name,c.language,c.country,c.city,c.zip,c.street,c.email,EXISTS(SELECT 1 FROM main.laboratories l WHERE l.id=c.lab_id) FROM main.clients c WHERE (?1 IS NULL OR (c.lab_id,c.practice_id)>(?1,?2)) ORDER BY c.lab_id,c.practice_id LIMIT ?3").map_err(|_|Error::Query)?;
        let mut query=stmt.query(params![lab,practice,limit]).map_err(|_|Error::Query)?;
        let mut rows=Vec::new();let mut last=None;let mut next=None;
        while let Some(row)=query.next().map_err(|_|Error::Query)?{
            if rows.len()==size{next=last;break;}
            let lab=key(row,0)?;let practice=key(row,1)?;
            rows.push(Practice{
                key:ExternalKey{source:self.identity,entity:EntityKey::Practice{lab,practice}},
                laboratory:ExternalKey{source:self.identity,entity:EntityKey::Laboratory(lab)},
                name:text(row,2)?,language:text(row,3)?,country:text(row,4)?,city:text(row,5)?,postal_code:text(row,6)?,street:text(row,7)?,email:text(row,8)?,
                laboratory_exists:row.get(9).map_err(|_|Error::Query)?,
            });
            last=Some((lab,practice));
        }
        Ok(Page{rows,next})
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::{tests::fixture,DatabaseIdentity};
    fn snapshot()->Snapshot{
        let conn=fixture();
        conn.execute_batch("INSERT INTO laboratories(id,name) VALUES(1,'Fixture lab'),(2,'Second lab'); INSERT INTO clients(lab_id,practice_id,name,zip) VALUES(1,1,'Practice A','00123'),(1,2,'Practice B',NULL),(2,1,'Practice C',NULL),(9,1,'Orphan',NULL);").unwrap();
        Snapshot{conn,identity:DatabaseIdentity::from_bytes([7;16]).unwrap()}
    }
    #[test]fn stable_pages_and_composite_keys(){
        let s=snapshot();
        let first=s.practices(None,2).unwrap();
        assert_eq!(first.rows.len(),2);
        assert_eq!(first.rows[0].postal_code.as_deref(),Some("00123"));
        assert_eq!(first.next,Some((1,2)));
        let second=s.practices(first.next,2).unwrap();
        assert_eq!(second.rows.len(),2);
        assert!(first.rows[0].key!=second.rows[0].key);
        assert!(second.rows[0].laboratory_exists);
        assert!(!second.rows[1].laboratory_exists);
        assert_eq!(second.next,None);
        let labs=s.laboratories(None,1).unwrap();
        assert_eq!(labs.next,Some(1));
        assert_eq!(s.laboratories(labs.next,1).unwrap().next,None);
    }
    #[test]fn refuses_invalid_pages_and_fields(){
        let s=snapshot();
        assert!(matches!(s.practices(None,0),Err(Error::InvalidPage)));
        assert!(matches!(s.laboratories(None,251),Err(Error::InvalidPage)));
        s.conn.execute("UPDATE clients SET email=?1 WHERE lab_id=1 AND practice_id=1",[ "x".repeat(MAX_TEXT+1) ]).unwrap();
        assert!(matches!(s.practices(None,10),Err(Error::InvalidRecord)));
    }
}
