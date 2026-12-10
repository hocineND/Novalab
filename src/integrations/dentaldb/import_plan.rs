//! Advisory migration preview. No mutation, approval token, or implicit merge.
use super::{Snapshot,Error,GuidState,Reference,CaseIssue,Orphans,DatabaseIdentity};
use super::super::external_identity::{ExternalKey,Index,Match};
use std::collections::{HashMap,HashSet};
const PAGE:usize=250;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Disposition{ProposeNew,ReviewExisting(i64),Blocked}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum PlanBlocker{SourceIssues,IdentityConflict,DependencyConflict,IncompleteValidation,SourceOrphans}
pub struct PlanItem{
    pub source_row:i64,
    pub key:Option<ExternalKey>,
    pub disposition:Disposition,
    pub issues:Vec<CaseIssue>,
    pub blockers:Vec<PlanBlocker>,
    /// Unmapped references must be resolved before a case can be created.
    pub dependencies:Vec<ExternalKey>,
}
#[derive(Debug,Default,PartialEq,Eq)]
pub struct PlanCounts{pub proposed_new:usize,pub existing_review:usize,pub blocked:usize}
pub struct ImportPlan{
    pub source:DatabaseIdentity,
    pub complete:bool,
    pub orphans:Orphans,
    pub blockers:Vec<PlanBlocker>,
    pub items:Vec<PlanItem>,
}
impl ImportPlan{
    pub fn counts(&self)->PlanCounts{
        let mut c=PlanCounts::default();
        for item in &self.items{
            match item.disposition{Disposition::ProposeNew=>c.proposed_new+=1,Disposition::ReviewExisting(_)=>c.existing_review+=1,Disposition::Blocked=>c.blocked+=1}
        }
        c
    }
    /// Even a clean proposal lacks verified catalogue mappings, permissions,
    /// persistent identity transactions and a fresh source recheck.
    pub fn can_apply(&self)->bool{false}
}
impl Snapshot{
    /// Mapping index must represent a reviewed snapshot of the local registry.
    /// No source content is modified; the preview holds only references/issues.
    pub fn plan_import(&self,mappings:&Index)->Result<ImportPlan,Error>{
        let validation=self.validate_import()?;
        let mut plan=ImportPlan{source:self.identity,complete:validation.complete,orphans:validation.orphans,blockers:Vec::new(),items:Vec::new()};
        if !plan.complete{
            plan.blockers.push(PlanBlocker::IncompleteValidation);
            return Ok(plan);
        }
        let o=&plan.orphans;
        if [o.practices,o.patients,o.technicians,o.tooth_work,o.treatment_parameters,o.material_parameters].iter().any(|n|*n>0){
            plan.blockers.push(PlanBlocker::SourceOrphans);
        }
        let mut reviews:HashMap<_,_>=validation.cases.into_iter().map(|r|(r.source_row,r.issues)).collect();
        let mut cursor=None;
        loop{
            let page=self.treatments(cursor,PAGE)?;
            for t in page.rows{
                let issues=reviews.remove(&t.source_row).ok_or(Error::InvalidRecord)?;
                let key=match t.guid{GuidState::Valid(k)=>Some(k),_=>None};
                let mut blockers=Vec::new();
                if !issues.is_empty(){blockers.push(PlanBlocker::SourceIssues);}
                let mut dependencies=Vec::new();
                let mut seen=HashSet::new();
                let mut dependency_conflict=false;
                for reference in [t.practice,t.patient,t.technician]{
                    if let Reference::Found(k)=reference{
                        match mappings.classify(k){
                            Match::New=>{if seen.insert(k){dependencies.push(k);}},
                            Match::Existing(_)=>{},
                            Match::ReviewDuplicate|Match::ReviewConflict=>dependency_conflict=true,
                        }
                    }
                }
                if dependency_conflict{blockers.push(PlanBlocker::DependencyConflict);}
                let disposition=match key.map(|k|mappings.classify(k)){
                    Some(Match::New)=>Disposition::ProposeNew,
                    Some(Match::Existing(id))=>Disposition::ReviewExisting(id),
                    Some(Match::ReviewDuplicate|Match::ReviewConflict)=>{
                        blockers.push(PlanBlocker::IdentityConflict);Disposition::Blocked
                    },
                    None=>Disposition::Blocked,
                };
                let disposition=if blockers.is_empty()&&plan.blockers.is_empty(){disposition}else{Disposition::Blocked};
                plan.items.push(PlanItem{source_row:t.source_row,key,disposition,issues,blockers,dependencies});
            }
            cursor=page.next;if cursor.is_none(){break;}
        }
        if !reviews.is_empty(){return Err(Error::InvalidRecord);}
        Ok(plan)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::tests::fixture;
    use super::super::super::external_identity::{EntityKey,ProjectGuid};
    const G:&str="12345678-1234-5678-90ab-123456789abc";
    fn snapshot()->Snapshot{
        let conn=fixture();
        conn.execute_batch("INSERT INTO laboratories(id) VALUES(1); INSERT INTO clients(lab_id,practice_id) VALUES(1,2); INSERT INTO patients(lab_id,practice_id,patient_id) VALUES(1,2,3); INSERT INTO Treatment(treatment_id,projectGUID,practice_lab_id,practice_pr_id,patient_lab_id,patient_practice_id,patient_patient_id) VALUES(1,'12345678-1234-5678-90ab-123456789abc',1,2,1,2,3); INSERT INTO ToothWork(id,treatment_id,ToothId,WorkTypeSN,MaterialSN) VALUES(1,1,11,'Fixture','Material');").unwrap();
        Snapshot{conn,identity:DatabaseIdentity::from_bytes([7;16]).unwrap()}
    }
    #[test]fn proposal_never_authorizes_creation_or_update(){
        let s=snapshot();let mut mappings=Index::default();
        let plan=s.plan_import(&mappings).unwrap();
        assert_eq!(plan.counts().proposed_new,1);
        assert_eq!(plan.items[0].dependencies.len(),2);
        assert!(!plan.can_apply());
        let k=ExternalKey{source:s.identity,entity:EntityKey::Project(ProjectGuid::parse(G).unwrap())};
        mappings.add_mapping(k,42);
        let plan=s.plan_import(&mappings).unwrap();
        assert_eq!(plan.items[0].disposition,Disposition::ReviewExisting(42));
        mappings.add_mapping(k,43);
        assert_eq!(s.plan_import(&mappings).unwrap().counts().blocked,1);
    }
    #[test]fn duplicate_and_orphan_sources_block_proposals(){
        let s=snapshot();
        s.conn.execute_batch("INSERT INTO Treatment(treatment_id,projectGUID,practice_lab_id,practice_pr_id,patient_lab_id,patient_practice_id,patient_patient_id,workParamInfoId,tech_lab_id,tech_tech_id,t_date,t_duedate,t_Notes) SELECT 2,projectGUID,practice_lab_id,practice_pr_id,patient_lab_id,patient_practice_id,patient_patient_id,workParamInfoId,tech_lab_id,tech_tech_id,t_date,t_duedate,t_Notes FROM Treatment WHERE treatment_id=1; INSERT INTO ToothWork(id,treatment_id) VALUES(99,99);").unwrap();
        let p=s.plan_import(&Index::default()).unwrap();
        assert_eq!(p.counts().blocked,2);
        assert!(p.blockers.contains(&PlanBlocker::SourceOrphans));
        assert!(p.items.iter().all(|i|i.issues.contains(&CaseIssue::DuplicateGuid)));
    }
}
