//! Minimal person references by default. Identifying patient details are opt-in
//! and never logged or written to the local database by this adapter.
use super::{Snapshot,Error,ExternalKey,EntityKey,Page};
use super::organisations::{key,limit,text};
use rusqlite::params;
pub struct PatientReference {
    pub key:ExternalKey,
    pub practice:ExternalKey,
    pub practice_exists:bool,
    pub laboratory_exists:bool,
}
pub struct TechnicianReference {
    pub key:ExternalKey,
    pub laboratory:ExternalKey,
    pub laboratory_exists:bool,
}
/// Raw optional source text, not a parsed date or inferred patient identity.
/// Intentionally no Debug implementation.
pub struct PatientDetails{
    pub first_name:Option<String>,
    pub last_name:Option<String>,
    pub birth_date_raw:Option<String>,
}
impl Snapshot{
    pub fn patients(&self,after:Option<(i64,i64,i64)>,size:usize)->Result<Page<PatientReference,(i64,i64,i64)>,Error>{
        let limit=limit(size)?;
        let (l,p,id)=match after{Some((l,p,i))=>(Some(l),Some(p),Some(i)),None=>(None,None,None)};
        let mut stmt=self.conn.prepare("SELECT p.lab_id,p.practice_id,p.patient_id,EXISTS(SELECT 1 FROM main.clients c WHERE c.lab_id=p.lab_id AND c.practice_id=p.practice_id),EXISTS(SELECT 1 FROM main.laboratories l WHERE l.id=p.lab_id) FROM main.patients p WHERE (?1 IS NULL OR (p.lab_id,p.practice_id,p.patient_id)>(?1,?2,?3)) ORDER BY p.lab_id,p.practice_id,p.patient_id LIMIT ?4").map_err(|_|Error::Query)?;
        let mut q=stmt.query(params![l,p,id,limit]).map_err(|_|Error::Query)?;
        let mut rows=Vec::new();let mut last=None;let mut next=None;
        while let Some(row)=q.next().map_err(|_|Error::Query)?{
            if rows.len()==size{next=last;break;}
            let lab=key(row,0)?;let practice=key(row,1)?;let patient=key(row,2)?;
            rows.push(PatientReference{
                key:ExternalKey{source:self.identity,entity:EntityKey::Patient{lab,practice,patient}},
                practice:ExternalKey{source:self.identity,entity:EntityKey::Practice{lab,practice}},
                practice_exists:row.get(3).map_err(|_|Error::Query)?,
                laboratory_exists:row.get(4).map_err(|_|Error::Query)?,
            });last=Some((lab,practice,patient));
        }
        Ok(Page{rows,next})
    }
    /// Explicit lookup for a selected patient, never a bulk name/date extraction.
    /// The application must enforce role and purpose authorization before calling.
    pub fn patient_details(&self,selected:ExternalKey)->Result<Option<PatientDetails>,Error>{
        if selected.source!=self.identity{return Err(Error::InvalidIdentity);}
        let EntityKey::Patient{lab,practice,patient}=selected.entity else{return Err(Error::InvalidIdentity);};
        let mut stmt=self.conn.prepare("SELECT fname,lname,dateOfBirth FROM main.patients WHERE lab_id=?1 AND practice_id=?2 AND patient_id=?3 LIMIT 2").map_err(|_|Error::Query)?;
        let mut q=stmt.query(params![lab,practice,patient]).map_err(|_|Error::Query)?;
        let Some(row)=q.next().map_err(|_|Error::Query)? else{return Ok(None);};
        let result=PatientDetails{first_name:text(row,0)?,last_name:text(row,1)?,birth_date_raw:text(row,2)?};
        if q.next().map_err(|_|Error::Query)?.is_some(){return Err(Error::InvalidRecord);}
        Ok(Some(result))
    }
    pub fn technicians(&self,after:Option<(i64,i64)>,size:usize)->Result<Page<TechnicianReference,(i64,i64)>,Error>{
        let limit=limit(size)?;
        let (l,t)=match after{Some((l,t))=>(Some(l),Some(t)),None=>(None,None)};
        let mut stmt=self.conn.prepare("SELECT t.lab_id,t.tech_id,EXISTS(SELECT 1 FROM main.laboratories l WHERE l.id=t.lab_id) FROM main.technicians t WHERE (?1 IS NULL OR (t.lab_id,t.tech_id)>(?1,?2)) ORDER BY t.lab_id,t.tech_id LIMIT ?3").map_err(|_|Error::Query)?;
        let mut q=stmt.query(params![l,t,limit]).map_err(|_|Error::Query)?;
        let mut rows=Vec::new();let mut last=None;let mut next=None;
        while let Some(row)=q.next().map_err(|_|Error::Query)?{
            if rows.len()==size{next=last;break;}
            let lab=key(row,0)?;let technician=key(row,1)?;
            rows.push(TechnicianReference{
                key:ExternalKey{source:self.identity,entity:EntityKey::Technician{lab,technician}},
                laboratory:ExternalKey{source:self.identity,entity:EntityKey::Laboratory(lab)},
                laboratory_exists:row.get(2).map_err(|_|Error::Query)?,
            });last=Some((lab,technician));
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
        conn.execute_batch("INSERT INTO laboratories(id) VALUES(1); INSERT INTO clients(lab_id,practice_id) VALUES(1,1),(1,2); INSERT INTO patients(lab_id,practice_id,patient_id,fname,lname,dateOfBirth) VALUES(1,1,1,'Fixture','A','2000-01-01'),(1,2,1,NULL,NULL,NULL),(2,1,1,NULL,NULL,NULL); INSERT INTO technicians(lab_id,tech_id) VALUES(1,1),(2,1);").unwrap();
        Snapshot{conn,identity:DatabaseIdentity::from_bytes([7;16]).unwrap()}
    }
    #[test]fn patient_references_and_selective_details(){
        let s=snapshot();let a=s.patients(None,1).unwrap();
        assert_eq!(a.next,Some((1,1,1)));
        assert!(a.rows[0].practice_exists&&a.rows[0].laboratory_exists);
        let b=s.patients(a.next,2).unwrap();
        assert_eq!(b.next,None);
        assert!(a.rows[0].key!=b.rows[0].key);
        assert!(!b.rows[1].practice_exists&&!b.rows[1].laboratory_exists);
        let details=s.patient_details(a.rows[0].key).unwrap().unwrap();
        assert_eq!(details.first_name.as_deref(),Some("Fixture"));
        assert_eq!(details.birth_date_raw.as_deref(),Some("2000-01-01"));
        let wrong=ExternalKey{source:DatabaseIdentity::from_bytes([8;16]).unwrap(),entity:a.rows[0].key.entity};
        assert!(matches!(s.patient_details(wrong),Err(Error::InvalidIdentity)));
    }
    #[test]fn technician_relationships(){
        let s=snapshot();let a=s.technicians(None,1).unwrap();
        assert!(a.rows[0].laboratory_exists);
        let b=s.technicians(a.next,1).unwrap();
        assert!(!b.rows[0].laboratory_exists);
        assert!(a.rows[0].key!=b.rows[0].key);
        assert_eq!(b.next,None);
        assert!(matches!(s.technicians(None,0),Err(Error::InvalidPage)));
    }
}
