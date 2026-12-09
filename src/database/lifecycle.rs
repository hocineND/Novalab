//! Explicit administrative lifecycle operations. No scheduled deletion.
use rusqlite::{params,Result as SqlResult};
use std::path::Path;
use super::open;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum RecordAction{CancelOrder(i64),RecoverOrder(i64),DeleteDentist(i64),ArchiveDentist(i64),RestoreDentist(i64),DeleteAgenda(i64),DeletePrescription(i64)}
impl RecordAction{
    pub fn label(self)->&'static str{match self{Self::CancelOrder(_)=>"Annuler la commande",Self::RecoverOrder(_)=>"Réactiver la commande",Self::DeleteDentist(_)=>"Supprimer le dentiste",Self::ArchiveDentist(_)=>"Archiver le dentiste",Self::RestoreDentist(_)=>"Réactiver le dentiste",Self::DeleteAgenda(_)=>"Supprimer l’événement",Self::DeletePrescription(_)=>"Supprimer la prescription"}}
    pub fn id(self)->i64{match self{Self::CancelOrder(id)|Self::RecoverOrder(id)|Self::DeleteDentist(id)|Self::ArchiveDentist(id)|Self::RestoreDentist(id)|Self::DeleteAgenda(id)|Self::DeletePrescription(id)=>id}}
    pub fn deletes(self)->bool{matches!(self,Self::DeleteDentist(_)|Self::DeleteAgenda(_)|Self::DeletePrescription(_))}
}
pub fn apply_record_action(path:&Path,action:RecordAction,actor:&str)->SqlResult<()>{
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let id=action.id();
    let changed=match action{
        RecordAction::CancelOrder(_)=>tx.execute("UPDATE orders SET cancelled=1 WHERE id=?1 AND cancelled=0 AND NOT EXISTS(SELECT 1 FROM invoice_orders WHERE order_id=?1) AND NOT EXISTS(SELECT 1 FROM prostheses WHERE order_id=?1 AND stage='livree')",[id])?,
        RecordAction::RecoverOrder(_)=>tx.execute("UPDATE orders SET cancelled=0 WHERE id=?1 AND cancelled=1",[id])?,
        RecordAction::DeleteDentist(_)=>tx.execute("DELETE FROM dentists WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM orders WHERE dentist_id=?1) AND NOT EXISTS(SELECT 1 FROM client_prices WHERE dentist_id=?1) AND NOT EXISTS(SELECT 1 FROM legacy_client_map WHERE dentist_id=?1)",[id])?,
        RecordAction::ArchiveDentist(_)=>tx.execute("UPDATE dentists SET active=0 WHERE id=?1 AND active=1",[id])?,
        RecordAction::RestoreDentist(_)=>tx.execute("UPDATE dentists SET active=1 WHERE id=?1 AND active=0",[id])?,
        RecordAction::DeleteAgenda(_)=>tx.execute("DELETE FROM agenda WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM legacy_agenda_map WHERE agenda_id=?1)",[id])?,
        RecordAction::DeletePrescription(_)=>{
            let safe:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM prostheses p WHERE p.id=?1 AND p.stage='reception' AND p.batch='' AND p.personnel_id IS NULL AND p.technician='' AND NOT EXISTS(SELECT 1 FROM invoice_orders WHERE order_id=p.order_id) AND NOT EXISTS(SELECT 1 FROM legacy_prosthesis_map WHERE prosthesis_id=p.id) AND NOT EXISTS(SELECT 1 FROM legacy_order_map WHERE order_id=p.order_id) AND NOT EXISTS(SELECT 1 FROM trace_history WHERE prosthesis_id=p.id) AND EXISTS(SELECT 1 FROM orders o WHERE o.id=p.order_id AND o.cancelled=0) AND NOT EXISTS(SELECT 1 FROM production_cost_entries WHERE prosthesis_id=p.id) AND NOT EXISTS(SELECT 1 FROM production_cost_review WHERE prosthesis_id=p.id) AND NOT EXISTS(SELECT 1 FROM resource_usage WHERE prosthesis_id=p.id) AND NOT EXISTS(SELECT 1 FROM actual_overhead_allocations WHERE prosthesis_id=p.id) AND NOT EXISTS(SELECT 1 FROM stock_movements WHERE prosthesis_id=p.id) AND NOT EXISTS(SELECT 1 FROM personnel_assignments WHERE prosthesis_id=p.id) AND NOT EXISTS(SELECT 1 FROM stage_history WHERE prosthesis_id=p.id AND (previous_stage IS NOT NULL OR new_stage<>'reception')))",[id],|r|r.get(0))?;
            if !safe{return Err(rusqlite::Error::InvalidQuery);}
            tx.execute("DELETE FROM stage_history WHERE prosthesis_id=?1",[id])?;
            tx.execute("DELETE FROM prostheses WHERE id=?1",[id])?
        }
    };
    if changed!=1{return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,?2,?3)",params![actor,action.label(),id.to_string()])?;
    tx.commit()
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn cancellation_preserves_history(){
        let path=std::env::temp_dir().join(format!("novalab-cancel-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        super::super::initialize(&path).unwrap();super::super::add_dentist(&path,"Test").unwrap();
        let d=super::super::load_dentists(&path).unwrap()[0].id;
        super::super::add_order(&path,"CANCEL",d,"","").unwrap();let id=super::super::load_orders(&path).unwrap()[0].id;
        super::super::add_prosthesis(&path,id,"Couronne","Zircone","11","A2","").unwrap();let p=super::super::load_prostheses(&path,id).unwrap()[0].id;
        apply_record_action(&path,RecordAction::CancelOrder(id),"admin").unwrap();
        assert_eq!(super::super::load_orders(&path).unwrap()[0].status,"cancelled");
        assert!(super::super::advance(&path,p,"reception").is_err());
        assert!(super::super::add_prosthesis(&path,id,"Couronne","Zircone","12","A2","").is_err());
        assert!(apply_record_action(&path,RecordAction::DeletePrescription(p),"admin").is_err());
        assert_eq!(super::super::load_history(&path,p).unwrap().len(),1);
        assert!(super::super::revise_due(&path,id,"2027-01-01").is_err());
        apply_record_action(&path,RecordAction::RecoverOrder(id),"admin").unwrap();
        // Production requires an active, structured technician assignment.
        assert!(super::super::advance(&path,p,"reception").is_err());
        super::super::add_personnel(&path,"Technicien test","").unwrap();
        let technician=super::super::load_personnel(&path).unwrap()[0].id;
        super::super::assign_personnel(&path,p,technician).unwrap();
        super::super::advance(&path,p,"reception").unwrap();
        assert_eq!(super::super::load_history(&path,p).unwrap().len(),2);
        let _=std::fs::remove_file(path);
    }
    #[test]fn manual_lifecycle(){
        let path=std::env::temp_dir().join(format!("novalab-delete-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        super::super::initialize(&path).unwrap();
        super::super::add_dentist(&path,"Test").unwrap();
        let id=super::super::load_dentists(&path).unwrap()[0].id;
        apply_record_action(&path,RecordAction::ArchiveDentist(id),"admin").unwrap();
        assert!(!super::super::load_dentists(&path).unwrap()[0].active);
        assert!(super::super::add_order(&path,"blocked",id,"","").is_err());
        apply_record_action(&path,RecordAction::RestoreDentist(id),"admin").unwrap();
        super::super::add_order(&path,"test",id,"","").unwrap();
        assert!(apply_record_action(&path,RecordAction::DeleteDentist(id),"admin").is_err());
        let order=super::super::load_orders(&path).unwrap()[0].id;
        super::super::add_prosthesis(&path,order,"Couronne","Zircone","11","A2","").unwrap();
        let p=super::super::load_prostheses(&path,order).unwrap()[0].id;
        apply_record_action(&path,RecordAction::DeletePrescription(p),"admin").unwrap();
        assert!(super::super::load_prostheses(&path,order).unwrap().is_empty());
        super::super::add_prosthesis(&path,order,"Couronne","Zircone","11","A2","").unwrap();
        let p=super::super::load_prostheses(&path,order).unwrap()[0].id;
        // Production requires an active, structured technician assignment.
        assert!(super::super::advance(&path,p,"reception").is_err());
        super::super::add_personnel(&path,"Technicien test","").unwrap();
        let technician=super::super::load_personnel(&path).unwrap()[0].id;
        super::super::assign_personnel(&path,p,technician).unwrap();
        super::super::advance(&path,p,"reception").unwrap();
        assert!(apply_record_action(&path,RecordAction::DeletePrescription(p),"admin").is_err());
        super::super::add_dentist(&path,"Unused").unwrap();
        let unused=super::super::load_dentists(&path).unwrap().into_iter().find(|d|d.name=="Unused").unwrap().id;
        apply_record_action(&path,RecordAction::DeleteDentist(unused),"admin").unwrap();
        let c=open(&path).unwrap();let count:i64=c.query_row("SELECT COUNT(*) FROM audit_log",[],|r|r.get(0)).unwrap();assert_eq!(count,4);drop(c);let _=std::fs::remove_file(path);
    }
}
