//! Read-only cross-record validation. An incomplete scan cannot clear a case.
use super::{Snapshot,Error,GuidState,Reference,WorkRole};
use super::super::external_identity::ExternalKey;
use std::collections::{HashMap,HashSet};
const PAGE:usize=250;
const MAX_CASES:usize=50_000;
const MAX_TECH_ROWS:usize=100_000;
#[derive(Debug,Clone,Copy,PartialEq,Eq,Hash)]
pub enum CaseIssue{
    MissingGuid,InvalidGuid,DuplicateGuid,PracticeUnresolved,PatientUnresolved,
    TechnicianUnresolved,PatientPracticeMismatch,NoToothRows,NoProductionCandidate,
    MissingTechnicalCode,MultipleShadeValues,MaterialCodeMismatch,
}
pub struct CaseReview{pub source_row:i64,pub issues:Vec<CaseIssue>}
#[derive(Debug,Default)]
pub struct Orphans{pub practices:u64,pub patients:u64,pub technicians:u64,pub tooth_work:u64,pub treatment_parameters:u64,pub material_parameters:u64}
pub struct Validation{pub cases:Vec<CaseReview>,pub orphans:Orphans,pub complete:bool}
impl Snapshot{
    pub fn validate_import(&self)->Result<Validation,Error>{
        let mut cases=Vec::new();
        let mut guids:HashMap<ExternalKey,Vec<usize>>=HashMap::new();
        let mut cursor=None;let mut technical=0usize;
        loop{
            let page=self.treatments(cursor,PAGE)?;
            for t in page.rows{
                if cases.len()==MAX_CASES{return Ok(Validation{cases:Vec::new(),orphans:Orphans::default(),complete:false});}
                let mut issues=Vec::new();
                match t.guid{
                    GuidState::Missing=>issues.push(CaseIssue::MissingGuid),
                    GuidState::Invalid=>issues.push(CaseIssue::InvalidGuid),
                    GuidState::Valid(g)=>guids.entry(g).or_default().push(cases.len()),
                }
                if !matches!(t.practice,Reference::Found(_)){issues.push(CaseIssue::PracticeUnresolved);}
                if !matches!(t.patient,Reference::Found(_)){issues.push(CaseIssue::PatientUnresolved);}
                if matches!(t.technician,Reference::Partial|Reference::Orphan(_)){issues.push(CaseIssue::TechnicianUnresolved);}
                if t.patient_practice_mismatch{issues.push(CaseIssue::PatientPracticeMismatch);}
                let mut tooth_cursor=None;let mut any=false;let mut production=false;
                let mut missing=false;let mut conflict=false;let mut mismatch=false;
                loop{
                    let teeth=self.tooth_work(t.source_row,tooth_cursor,PAGE)?;
                    for tooth in teeth.rows{
                        technical+=1;
                        if technical>MAX_TECH_ROWS{return Ok(Validation{cases:Vec::new(),orphans:Orphans::default(),complete:false});}
                        any=true;
                        if tooth.role==WorkRole::RequiresCatalogueReview{
                            production=true;
                            missing|=tooth.work_type.as_deref().is_none_or(|v|v.trim().is_empty())||tooth.material.as_deref().is_none_or(|v|v.trim().is_empty());
                        }
                        let mut pc=None;let mut shades:HashMap<Option<String>,HashSet<String>>=HashMap::new();
                        loop{
                            let params=self.material_parameters(t.source_row,tooth.source_row,pc,PAGE)?;
                            for p in params.rows{
                                technical+=1;
                                if technical>MAX_TECH_ROWS{return Ok(Validation{cases:Vec::new(),orphans:Orphans::default(),complete:false});}
                                if p.material.is_some()&&p.material!=tooth.material{mismatch=true;}
                                if let Some(shade)=p.shade_candidate(){let shade=shade.to_owned();shades.entry(p.material).or_default().insert(shade);}
                            }
                            pc=params.next;if pc.is_none(){break;}
                        }
                        conflict|=shades.values().any(|v|v.len()>1);
                    }
                    tooth_cursor=teeth.next;if tooth_cursor.is_none(){break;}
                }
                if !any{issues.push(CaseIssue::NoToothRows);}else if !production{issues.push(CaseIssue::NoProductionCandidate);}
                if missing{issues.push(CaseIssue::MissingTechnicalCode);}
                if conflict{issues.push(CaseIssue::MultipleShadeValues);}
                if mismatch{issues.push(CaseIssue::MaterialCodeMismatch);}
                cases.push(CaseReview{source_row:t.source_row,issues});
            }
            cursor=page.next;if cursor.is_none(){break;}
        }
        // Every occurrence is flagged, not just later duplicate rows.
        for indices in guids.values().filter(|v|v.len()>1){
            for &i in indices{cases[i].issues.push(CaseIssue::DuplicateGuid);}
        }
        let count=|sql:&str|self.conn.query_row(sql,[],|r|r.get::<_,u64>(0)).map_err(|_|Error::Query);
        let orphans=Orphans{
            practices:count("SELECT count(*) FROM main.clients c WHERE NOT EXISTS(SELECT 1 FROM main.laboratories l WHERE l.id=c.lab_id)")?,
            patients:count("SELECT count(*) FROM main.patients p WHERE NOT EXISTS(SELECT 1 FROM main.clients c WHERE c.lab_id=p.lab_id AND c.practice_id=p.practice_id) OR NOT EXISTS(SELECT 1 FROM main.laboratories l WHERE l.id=p.lab_id)")?,
            technicians:count("SELECT count(*) FROM main.technicians t WHERE NOT EXISTS(SELECT 1 FROM main.laboratories l WHERE l.id=t.lab_id)")?,
            tooth_work:count("SELECT count(*) FROM main.ToothWork w WHERE NOT EXISTS(SELECT 1 FROM main.Treatment t WHERE t.treatment_id=w.treatment_id)")?,
            treatment_parameters:count("SELECT count(*) FROM main.TreatmentValuedParameters p WHERE NOT EXISTS(SELECT 1 FROM main.Treatment t WHERE t.treatment_id=p.treatment_id)")?,
            material_parameters:count("SELECT count(*) FROM main.ValuedMaterialParameters p WHERE NOT EXISTS(SELECT 1 FROM main.ToothWork w WHERE w.id=p.toothwork_id)")?,
        };
        Ok(Validation{cases,orphans,complete:true})
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::{tests::fixture,DatabaseIdentity};
    #[test]fn duplicates_and_conflicts_are_retained(){
        let conn=fixture();
        conn.execute_batch("INSERT INTO Treatment(treatment_id,projectGUID) VALUES(1,'12345678-1234-5678-90ab-123456789abc'),(2,'{12345678-1234-5678-90AB-123456789ABC}'); INSERT INTO ToothWork(id,treatment_id,ToothId,WorkTypeSN,MaterialSN) VALUES(1,1,11,'Fixture','M'),(2,2,12,'Antagonist','Healthy'),(3,99,13,'Fixture','M'); INSERT INTO ValuedMaterialParameters(id,toothwork_id,PARAM_TYPE,MaterialSN,MaterialPropertySN,ValueSN) VALUES(1,1,'TEXTUAL','M','Color','A2'),(2,1,'TEXTUAL','M','Color','A3'),(3,99,'TEXTUAL','M','Color','A1');").unwrap();
        let s=Snapshot{conn,identity:DatabaseIdentity::from_bytes([7;16]).unwrap()};
        let v=s.validate_import().unwrap();
        assert!(v.complete);
        assert!(v.cases.iter().all(|c|c.issues.contains(&CaseIssue::DuplicateGuid)));
        assert!(v.cases[0].issues.contains(&CaseIssue::MultipleShadeValues));
        assert!(v.cases[1].issues.contains(&CaseIssue::NoProductionCandidate));
        assert_eq!(v.orphans.tooth_work,1);
        assert_eq!(v.orphans.material_parameters,1);
    }
}
