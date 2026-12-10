//! Read-only identity reconciliation for adapter-supplied evidence.
//! No XML field guesses, automatic linking, or patient name matching.
use super::external_identity::{ProjectGuid,ExternalKey,EntityKey,Index,Match};
use super::project_exchange::{Namespace,ProjectIdentity};
use super::dentaldb::{DatabaseIdentity,GuidState,Reference,Treatment};
#[derive(Clone,Copy,PartialEq,Eq)]
pub enum GuidEvidence{Missing,Invalid,Valid(ProjectGuid)}
impl GuidEvidence{
    pub fn from_text(value:Option<&str>)->Self{
        match value{None=>Self::Missing,Some(s) if s.trim().is_empty()=>Self::Missing,Some(s)=>match ProjectGuid::parse(s){Ok(g)=>Self::Valid(g),Err(_)=>Self::Invalid}}
    }
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Blocker{MissingGuid,InvalidGuid,InstallationUnconfirmed,IncompleteSnapshot,MissingDatabaseProject,DuplicateDatabaseProject,PatientPracticeMismatch,UnresolvedPractice,UnresolvedPatient,IdentityConflict,DependencyConflict,UnmappedPractice,UnmappedPatient}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Disposition{ProposeNew,ReviewExisting(i64),Blocked}
pub struct Plan{pub identity:Option<ProjectIdentity>,pub disposition:Disposition,pub blockers:Vec<Blocker>,pub practice:Option<i64>,pub patient:Option<i64>}
impl Plan{pub fn can_apply(&self)->bool{false}}
/// complete must mean a full, consistent snapshot from the stated database.
/// Caller is responsible for authenticating source and detecting cloned databases.
pub fn reconcile(source:Namespace,guid:GuidEvidence,rows:&[Treatment],complete:bool,index:&Index)->Plan{
    let mut p=Plan{identity:None,disposition:Disposition::Blocked,blockers:Vec::new(),practice:None,patient:None};
    let g=match guid{GuidEvidence::Valid(g)=>g,GuidEvidence::Missing=>{p.blockers.push(Blocker::MissingGuid);return p;},GuidEvidence::Invalid=>{p.blockers.push(Blocker::InvalidGuid);return p;}};
    let identity=ProjectIdentity{namespace:source,guid:g};p.identity=Some(identity);
    let Some(key)=identity.database_key()else{p.blockers.push(Blocker::InstallationUnconfirmed);return p;};
    if !complete||rows.len()>50000{p.blockers.push(Blocker::IncompleteSnapshot);return p;}
    let mut matching=rows.iter().filter(|r|r.guid==GuidState::Valid(key));
    let Some(row)=matching.next()else{p.blockers.push(Blocker::MissingDatabaseProject);return p;};
    if matching.next().is_some(){p.blockers.push(Blocker::DuplicateDatabaseProject);return p;}
    if row.patient_practice_mismatch{p.blockers.push(Blocker::PatientPracticeMismatch);}
    fn dependency(r:Reference,source:DatabaseIdentity,patient:bool,index:&Index,blockers:&mut Vec<Blocker>)->Option<i64>{
        let unresolved=if patient{Blocker::UnresolvedPatient}else{Blocker::UnresolvedPractice};
        let Reference::Found(k)=r else{blockers.push(unresolved);return None;};
        if k.source!=source||!matches!((patient,k.entity),(true,EntityKey::Patient{..})|(false,EntityKey::Practice{..})){blockers.push(unresolved);return None;}
        match index.classify(k){
            Match::Existing(id)=>Some(id),
            Match::New=>{blockers.push(if patient{Blocker::UnmappedPatient}else{Blocker::UnmappedPractice});None},
            _=>{blockers.push(Blocker::DependencyConflict);None}
        }
    }
    if let (Reference::Found(a),Reference::Found(b))=(row.practice,row.patient){
        if let (EntityKey::Practice{lab,practice},EntityKey::Patient{lab:l,practice:pr,..})=(a.entity,b.entity){
            if (lab,practice)!=(l,pr)&&!p.blockers.contains(&Blocker::PatientPracticeMismatch){p.blockers.push(Blocker::PatientPracticeMismatch);}
        }
    }
    p.practice=dependency(row.practice,key.source,false,index,&mut p.blockers);
    p.patient=dependency(row.patient,key.source,true,index,&mut p.blockers);
    let candidate=match index.classify(key){
        Match::New=>Disposition::ProposeNew,
        Match::Existing(id)=>Disposition::ReviewExisting(id),
        _=>{p.blockers.push(Blocker::IdentityConflict);Disposition::Blocked}
    };
    if p.blockers.is_empty(){p.disposition=candidate;}
    p
}
#[cfg(test)]
mod tests{
    use super::*;
    fn guid()->ProjectGuid{ProjectGuid::parse("12345678-1234-5678-90ab-123456789abc").unwrap()}
    fn row(source:DatabaseIdentity)->Treatment{
        Treatment{source_row:1,guid:GuidState::Valid(ExternalKey{source,entity:EntityKey::Project(guid())}),
            practice:Reference::Found(ExternalKey{source,entity:EntityKey::Practice{lab:1,practice:2}}),
            patient:Reference::Found(ExternalKey{source,entity:EntityKey::Patient{lab:1,practice:2,patient:3}}),
            technician:Reference::Missing,patient_practice_mismatch:false,created:None,due:None,catalogue_info_id:None}
    }
    #[test]fn exact_source_and_dependencies_required(){
        let s=DatabaseIdentity::from_bytes([1;16]).unwrap();let ns=Namespace::Database(s);let g=GuidEvidence::Valid(guid());
        let mut i=Index::default();
        for r in [row(s).practice,row(s).patient]{if let Reference::Found(k)=r{i.add_mapping(k,42);}}
        let p=reconcile(ns,g,&[row(s)],true,&i);assert_eq!(p.disposition,Disposition::ProposeNew);assert!(!p.can_apply());
        i.add_mapping(ExternalKey{source:s,entity:EntityKey::Project(guid())},7);
        assert_eq!(reconcile(ns,g,&[row(s)],true,&i).disposition,Disposition::ReviewExisting(7));
        assert_eq!(reconcile(ns,g,&[row(s),row(s)],true,&i).blockers,vec![Blocker::DuplicateDatabaseProject]);
        assert_eq!(reconcile(ns,g,&[row(s)],false,&i).blockers,vec![Blocker::IncompleteSnapshot]);
        let other=DatabaseIdentity::from_bytes([2;16]).unwrap();
        assert_eq!(reconcile(ns,g,&[row(other)],true,&i).blockers,vec![Blocker::MissingDatabaseProject]);
        assert_eq!(reconcile(Namespace::Installation(guid()),g,&[],true,&i).blockers,vec![Blocker::InstallationUnconfirmed]);
    }
}
