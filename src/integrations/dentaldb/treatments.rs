//! Bounded treatment metadata extraction. No clinical or manufacturing decisions.
use super::{Snapshot,Error,ExternalKey,EntityKey,Page};
use super::organisations::{key,limit,text};
use crate::integrations::external_identity::ProjectGuid;
use rusqlite::{Row,params,types::ValueRef};
#[derive(Clone,Copy,PartialEq,Eq)]
pub enum GuidState{Valid(ExternalKey),Missing,Invalid}
#[derive(Clone,Copy,PartialEq,Eq)]
pub enum Reference{Missing,Partial,Found(ExternalKey),Orphan(ExternalKey)}
/// Preserve source representation; no guessed timestamp epoch or time zone.
#[derive(Clone)]
pub enum RawDate{Integer(i64),Real(f64),Text(String)}
pub struct Treatment{
    pub source_row:i64,
    pub guid:GuidState,
    pub practice:Reference,
    pub patient:Reference,
    pub technician:Reference,
    pub patient_practice_mismatch:bool,
    pub created:Option<RawDate>,
    pub due:Option<RawDate>,
    pub catalogue_info_id:Option<i64>,
}
pub struct Parameter{
    pub source_row:i64,
    pub kind:Option<String>,
    pub name:Option<String>,
    pub value:Option<String>,
}
fn optional_id(row:&Row<'_>,index:usize)->Result<Option<i64>,Error>{
    row.get(index).map_err(|_|Error::InvalidRecord)
}
fn date(row:&Row<'_>,index:usize)->Result<Option<RawDate>,Error>{
    match row.get_ref(index).map_err(|_|Error::Query)?{
        ValueRef::Null=>Ok(None),
        ValueRef::Integer(n)=>Ok(Some(RawDate::Integer(n))),
        ValueRef::Real(n) if n.is_finite()=>Ok(Some(RawDate::Real(n))),
        ValueRef::Text(_)=>Ok(text(row,index)?.map(RawDate::Text)),
        _=>Err(Error::InvalidRecord),
    }
}
fn reference(source:super::DatabaseIdentity,entity:Option<EntityKey>,all_missing:bool,exists:bool)->Reference{
    match entity{
        Some(entity)=>{let k=ExternalKey{source,entity};if exists{Reference::Found(k)}else{Reference::Orphan(k)}},
        None if all_missing=>Reference::Missing,
        None=>Reference::Partial,
    }
}
impl Snapshot{
    pub fn treatments(&self,after:Option<i64>,size:usize)->Result<Page<Treatment,i64>,Error>{
        let cap=limit(size)?;
        let mut stmt=self.conn.prepare("SELECT t.treatment_id,t.projectGUID,t.practice_lab_id,t.practice_pr_id,t.patient_lab_id,t.patient_practice_id,t.patient_patient_id,t.tech_lab_id,t.tech_tech_id,t.t_date,t.t_duedate,t.workParamInfoId, EXISTS(SELECT 1 FROM main.clients c WHERE c.lab_id=t.practice_lab_id AND c.practice_id=t.practice_pr_id), EXISTS(SELECT 1 FROM main.patients p WHERE p.lab_id=t.patient_lab_id AND p.practice_id=t.patient_practice_id AND p.patient_id=t.patient_patient_id), EXISTS(SELECT 1 FROM main.technicians x WHERE x.lab_id=t.tech_lab_id AND x.tech_id=t.tech_tech_id) FROM main.Treatment t WHERE (?1 IS NULL OR t.treatment_id>?1) ORDER BY t.treatment_id LIMIT ?2").map_err(|_|Error::Query)?;
        let mut q=stmt.query(params![after,cap]).map_err(|_|Error::Query)?;
        let mut rows=Vec::new();let mut last=None;let mut next=None;
        while let Some(row)=q.next().map_err(|_|Error::Query)?{
            if rows.len()==size{next=last;break;}
            let id=key(row,0)?;
            let guid=match text(row,1){
                Ok(None)=>GuidState::Missing,
                Ok(Some(s)) if s.trim().is_empty()=>GuidState::Missing,
                Ok(Some(s))=>match ProjectGuid::parse(&s){Ok(g)=>GuidState::Valid(ExternalKey{source:self.identity,entity:EntityKey::Project(g)}),Err(_)=>GuidState::Invalid},
                Err(Error::InvalidRecord)=>GuidState::Invalid,
                Err(e)=>return Err(e),
            };
            let (pl,pp)=(optional_id(row,2)?,optional_id(row,3)?);
            let (ul,up,ui)=(optional_id(row,4)?,optional_id(row,5)?,optional_id(row,6)?);
            let (tl,ti)=(optional_id(row,7)?,optional_id(row,8)?);
            let practice=pl.zip(pp).map(|(lab,practice)|EntityKey::Practice{lab,practice});
            let patient=ul.zip(up).zip(ui).map(|((lab,practice),patient)|EntityKey::Patient{lab,practice,patient});
            let technician=tl.zip(ti).map(|(lab,technician)|EntityKey::Technician{lab,technician});
            let mismatch=pl.zip(pp).zip(ul.zip(up)).is_some_and(|(a,b)|a!=b);
            rows.push(Treatment{source_row:id,guid,
                practice:reference(self.identity,practice,pl.is_none()&&pp.is_none(),row.get(12).map_err(|_|Error::Query)?),
                patient:reference(self.identity,patient,ul.is_none()&&up.is_none()&&ui.is_none(),row.get(13).map_err(|_|Error::Query)?),
                technician:reference(self.identity,technician,tl.is_none()&&ti.is_none(),row.get(14).map_err(|_|Error::Query)?),
                patient_practice_mismatch:mismatch,created:date(row,9)?,due:date(row,10)?,catalogue_info_id:optional_id(row,11)?});
            last=Some(id);
        }
        Ok(Page{rows,next})
    }
    /// Notes are retrieved separately, only for an explicitly selected source row.
    /// Caller must enforce authorization. No automatic transfer of clinical notes.
    pub fn treatment_notes(&self,id:i64)->Result<Option<String>,Error>{
        let mut stmt=self.conn.prepare("SELECT t_Notes FROM main.Treatment WHERE treatment_id=?1").map_err(|_|Error::Query)?;
        let mut q=stmt.query([id]).map_err(|_|Error::Query)?;
        match q.next().map_err(|_|Error::Query)?{Some(row)=>text(row,0),None=>Ok(None)}
    }
    pub fn treatment_parameters(&self,treatment:i64,after:Option<i64>,size:usize)->Result<Page<Parameter,i64>,Error>{
        let cap=limit(size)?;
        let mut stmt=self.conn.prepare("SELECT id,PARAM_TYPE,ParamSN,ValueSN FROM main.TreatmentValuedParameters WHERE treatment_id=?1 AND (?2 IS NULL OR id>?2) ORDER BY id LIMIT ?3").map_err(|_|Error::Query)?;
        let mut q=stmt.query(params![treatment,after,cap]).map_err(|_|Error::Query)?;
        let mut rows=Vec::new();let mut last=None;let mut next=None;
        while let Some(row)=q.next().map_err(|_|Error::Query)?{
            if rows.len()==size{next=last;break;}
            let id=key(row,0)?;
            rows.push(Parameter{source_row:id,kind:text(row,1)?,name:text(row,2)?,value:text(row,3)?});
            last=Some(id);
        }
        Ok(Page{rows,next})
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::{tests::fixture,DatabaseIdentity};
    #[test]fn treatment_references_and_raw_parameters(){
        let conn=fixture();
        conn.execute_batch("INSERT INTO laboratories(id) VALUES(1); INSERT INTO clients(lab_id,practice_id) VALUES(1,2); INSERT INTO patients(lab_id,practice_id,patient_id) VALUES(1,2,3); INSERT INTO Treatment(treatment_id,projectGUID,practice_lab_id,practice_pr_id,patient_lab_id,patient_practice_id,patient_patient_id,t_date,t_Notes) VALUES(1,'12345678-1234-5678-90ab-123456789abc',1,2,1,2,3,123,'Fixture'),(2,'bad',1,2,1,9,3,NULL,NULL),(3,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL); INSERT INTO TreatmentValuedParameters(id,treatment_id,PARAM_TYPE,ParamSN,ValueSN) VALUES(1,1,'TEXTUAL','ToothColor','A2'),(2,2,'TEXTUAL','Unknown','Other');").unwrap();
        let s=Snapshot{conn,identity:DatabaseIdentity::from_bytes([7;16]).unwrap()};
        let a=s.treatments(None,2).unwrap();
        assert_eq!(a.next,Some(2));
        assert!(matches!(a.rows[0].guid,GuidState::Valid(_)));
        assert!(matches!(a.rows[0].patient,Reference::Found(_)));
        assert!(matches!(a.rows[0].created.as_ref(),Some(RawDate::Integer(123))));
        assert!(matches!(a.rows[1].guid,GuidState::Invalid));
        assert!(matches!(a.rows[1].patient,Reference::Orphan(_)));
        assert!(a.rows[1].patient_practice_mismatch);
        assert!(matches!(s.treatments(a.next,2).unwrap().rows[0].guid,GuidState::Missing));
        assert_eq!(s.treatment_notes(1).unwrap().as_deref(),Some("Fixture"));
        let p=s.treatment_parameters(1,None,10).unwrap();
        assert_eq!(p.rows.len(),1);assert_eq!(p.rows[0].value.as_deref(),Some("A2"));
    }
}
