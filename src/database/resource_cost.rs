//! Versioned labour/machine rates and recorded usage. Currency is integer centimes.
use rusqlite::{params,Connection,OptionalExtension,TransactionBehavior,Result as SqlResult};
use std::path::Path;
use crate::auth::{Account,Role};

pub(super) fn migrate(c:&Connection)->SqlResult<()>{
    c.execute_batch("CREATE TABLE cost_resources(
        id INTEGER PRIMARY KEY,kind TEXT NOT NULL CHECK(kind IN ('labour','machine')),
        name TEXT NOT NULL CHECK(length(trim(name))>0),personnel_id INTEGER REFERENCES personnel(id),
        active INTEGER NOT NULL DEFAULT 1 CHECK(active IN(0,1)),
        CHECK(kind='labour' OR personnel_id IS NULL)
    );
    CREATE UNIQUE INDEX resource_personnel ON cost_resources(personnel_id) WHERE personnel_id IS NOT NULL;
    CREATE TABLE resource_rates(
        id INTEGER PRIMARY KEY,resource_id INTEGER NOT NULL REFERENCES cost_resources(id),
        hourly_minor INTEGER NOT NULL CHECK(hourly_minor>=0),
        basis TEXT NOT NULL CHECK(basis IN ('manual','labour_budget','machine_budget')),
        annual_budget_minor INTEGER CHECK(annual_budget_minor>=0),
        productive_minutes INTEGER CHECK(productive_minutes>0),
        acquisition_minor INTEGER CHECK(acquisition_minor>=0),residual_minor INTEGER CHECK(residual_minor>=0),
        life_months INTEGER CHECK(life_months>0),annual_maintenance_minor INTEGER CHECK(annual_maintenance_minor>=0),
        power_watts INTEGER CHECK(power_watts>=0),energy_kwh_minor INTEGER CHECK(energy_kwh_minor>=0),
        actor TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT(datetime('now'))
    );
    CREATE INDEX resource_rate_latest ON resource_rates(resource_id,id);
    CREATE TABLE resource_usage(
        id INTEGER PRIMARY KEY,prosthesis_id INTEGER NOT NULL REFERENCES prostheses(id),
        resource_id INTEGER NOT NULL REFERENCES cost_resources(id),rate_id INTEGER NOT NULL REFERENCES resource_rates(id),
        kind TEXT NOT NULL CHECK(kind IN ('labour','machine')),name TEXT NOT NULL,
        minutes INTEGER NOT NULL CHECK(minutes BETWEEN 1 AND 10080),
        hourly_minor INTEGER NOT NULL CHECK(hourly_minor>=0),amount_minor INTEGER NOT NULL CHECK(amount_minor>=0),
        description TEXT NOT NULL,actor TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT(datetime('now')),
        voided INTEGER NOT NULL DEFAULT 0 CHECK(voided IN(0,1))
    );
    CREATE INDEX resource_usage_prosthesis ON resource_usage(prosthesis_id,id);")
}
#[derive(Debug,Clone)]
pub enum RateBasis{
    Manual{hourly:i64},
    LabourBudget{annual_budget:i64,productive_minutes:i64},
    MachineBudget{acquisition:i64,residual:i64,life_months:i64,annual_maintenance:i64,productive_minutes:i64,power_watts:i64,energy_kwh:i64},
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct RateBreakdown{pub depreciation:i64,pub maintenance:i64,pub energy:i64,pub hourly:i64}
fn round(n:i128,d:i128)->Option<i64>{if n<0||d<=0{return None;}i64::try_from(n.checked_add(d/2)?/d).ok()}
/// Productive minutes are annual; electricity is cost per operating hour at stated average power.
/// Labour budget includes employer costs, not just net salary. No default rates.
pub fn calculate_resource_rate(b:&RateBasis)->Option<RateBreakdown>{
    let zero=|hourly|Some(RateBreakdown{depreciation:0,maintenance:0,energy:0,hourly});
    match *b{
        RateBasis::Manual{hourly} if hourly>=0=>zero(hourly),
        RateBasis::LabourBudget{annual_budget,productive_minutes} if annual_budget>=0&&(1..=525600).contains(&productive_minutes)=>{
            zero(round(i128::from(annual_budget)*60,i128::from(productive_minutes))?)
        },
        RateBasis::MachineBudget{acquisition,residual,life_months,annual_maintenance,productive_minutes,power_watts,energy_kwh}
            if acquisition>=residual&&residual>=0&&(1..=1200).contains(&life_months)&&annual_maintenance>=0&&(1..=525600).contains(&productive_minutes)&&power_watts>=0&&energy_kwh>=0=>{
            let depreciation=round(i128::from(acquisition-residual)*12*60,i128::from(life_months)*i128::from(productive_minutes))?;
            let maintenance=round(i128::from(annual_maintenance)*60,i128::from(productive_minutes))?;
            let energy=round(i128::from(power_watts)*i128::from(energy_kwh),1000)?;
            Some(RateBreakdown{depreciation,maintenance,energy,hourly:depreciation.checked_add(maintenance)?.checked_add(energy)?})
        },
        _=>None,
    }
}
#[derive(Debug,Clone)]
pub struct CostResource{pub id:i64,pub kind:String,pub name:String,pub personnel_id:Option<i64>,pub active:bool,pub rate_id:Option<i64>,pub hourly:Option<i64>}
#[derive(Debug,Clone)]
pub struct ResourceUsage{pub id:i64,pub resource:i64,pub rate:i64,pub kind:String,pub name:String,pub minutes:i64,pub hourly:i64,pub amount:i64,pub description:String,pub date:String}
fn admin(c:&Connection,actor:&Account)->Result<(),String>{
    if actor.role!=Role::Admin||!c.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND role='admin' AND session_version=?2)",params![actor.id,actor.session_version],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())?{return Err("Accès administrateur requis.".into());}Ok(())
}
fn valid_text(s:&str)->bool{!s.trim().is_empty()&&s.chars().count()<=160&&!s.chars().any(char::is_control)}
pub fn create_cost_resource(path:&Path,actor:&Account,kind:&str,name:&str,personnel:Option<i64>)->Result<i64,String>{
    let err=|e:rusqlite::Error|e.to_string();
    if !matches!(kind,"labour"|"machine")||!valid_text(name)||kind=="machine"&&personnel.is_some(){return Err("Ressource invalide.".into());}
    let mut c=super::open(path).map_err(err)?;let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;admin(&tx,actor)?;
    if let Some(id)=personnel{if !tx.query_row("SELECT EXISTS(SELECT 1 FROM personnel WHERE id=?1 AND active=1)",[id],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Collaborateur indisponible.".into());}}
    tx.execute("INSERT INTO cost_resources(kind,name,personnel_id) VALUES(?1,?2,?3)",params![kind,name.trim(),personnel]).map_err(err)?;
    let id=tx.last_insert_rowid();tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Ressource de coût créée',?2)",params![actor.username,id.to_string()]).map_err(err)?;
    tx.commit().map_err(err)?;Ok(id)
}
pub fn cost_resources(path:&Path)->SqlResult<Vec<CostResource>>{
    let c=super::open(path)?;let mut q=c.prepare("SELECT r.id,r.kind,r.name,r.personnel_id,r.active,v.id,v.hourly_minor FROM cost_resources r LEFT JOIN resource_rates v ON v.id=(SELECT MAX(id) FROM resource_rates WHERE resource_id=r.id) ORDER BY r.kind,r.name,r.id")?;
    let rows=q.query_map([],|r|Ok(CostResource{id:r.get(0)?,kind:r.get(1)?,name:r.get(2)?,personnel_id:r.get(3)?,active:r.get(4)?,rate_id:r.get(5)?,hourly:r.get(6)?}))?;
    rows.collect()
}
pub fn save_resource_rate(path:&Path,actor:&Account,resource:i64,basis:&RateBasis)->Result<i64,String>{
    let err=|e:rusqlite::Error|e.to_string();let rate=calculate_resource_rate(basis).ok_or("Paramètres de coût invalides.")?;
    let mut c=super::open(path).map_err(err)?;let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;admin(&tx,actor)?;
    let kind:String=tx.query_row("SELECT kind FROM cost_resources WHERE id=?1 AND active=1",[resource],|r|r.get(0)).map_err(err)?;
    let (label,budget,minutes,acquisition,residual,life,maintenance,power,energy)=match *basis{
        RateBasis::Manual{..}=>("manual",None,None,None,None,None,None,None,None),
        RateBasis::LabourBudget{annual_budget,productive_minutes} if kind=="labour"=>("labour_budget",Some(annual_budget),Some(productive_minutes),None,None,None,None,None,None),
        RateBasis::MachineBudget{acquisition,residual,life_months,annual_maintenance,productive_minutes,power_watts,energy_kwh} if kind=="machine"=>("machine_budget",None,Some(productive_minutes),Some(acquisition),Some(residual),Some(life_months),Some(annual_maintenance),Some(power_watts),Some(energy_kwh)),
        _=>return Err("Mode de calcul incompatible.".into()),
    };
    tx.execute("INSERT INTO resource_rates(resource_id,hourly_minor,basis,annual_budget_minor,productive_minutes,acquisition_minor,residual_minor,life_months,annual_maintenance_minor,power_watts,energy_kwh_minor,actor) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",params![resource,rate.hourly,label,budget,minutes,acquisition,residual,life,maintenance,power,energy,actor.username]).map_err(err)?;
    let id=tx.last_insert_rowid();tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Taux de ressource enregistré',?2)",params![actor.username,id.to_string()]).map_err(err)?;
    tx.commit().map_err(err)?;Ok(id)
}
pub fn record_resource_usage(path:&Path,actor:&Account,prosthesis:i64,resource:i64,expected_rate:i64,minutes:i64,description:&str)->Result<i64,String>{
    let err=|e:rusqlite::Error|e.to_string();if !(1..=10080).contains(&minutes)||!valid_text(description){return Err("Durée ou description invalide.".into());}
    let mut c=super::open(path).map_err(err)?;let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;admin(&tx,actor)?;
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=?1 AND o.cancelled=0)",[prosthesis],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Prothèse indisponible.".into());}
    let (kind,name,rate,hourly):(String,String,i64,i64)=tx.query_row("SELECT r.kind,r.name,v.id,v.hourly_minor FROM cost_resources r JOIN resource_rates v ON v.id=(SELECT MAX(id) FROM resource_rates WHERE resource_id=r.id) WHERE r.id=?1 AND r.active=1",[resource],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(err)?.ok_or("Ressource ou taux indisponible.")?;
    if rate!=expected_rate{return Err("Le taux a changé. Rechargez avant confirmation.".into());}
    let amount=super::proportional_cost(hourly,minutes,60).ok_or("Coût hors limites.")?;
    tx.execute("INSERT INTO resource_usage(prosthesis_id,resource_id,rate_id,kind,name,minutes,hourly_minor,amount_minor,description,actor) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",params![prosthesis,resource,rate,kind,name,minutes,hourly,amount,description.trim(),actor.username]).map_err(err)?;
    let id=tx.last_insert_rowid();super::costing::invalidate_cost_review(&tx,prosthesis).map_err(err)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Temps de ressource imputé',?2)",params![actor.username,format!("{prosthesis}/{id}")]).map_err(err)?;
    tx.commit().map_err(err)?;Ok(id)
}
pub fn void_resource_usage(path:&Path,actor:&Account,prosthesis:i64,usage:i64)->Result<(),String>{
    let err=|e:rusqlite::Error|e.to_string();let mut c=super::open(path).map_err(err)?;let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;admin(&tx,actor)?;
    if tx.execute("UPDATE resource_usage SET voided=1 WHERE id=?1 AND prosthesis_id=?2 AND voided=0 AND EXISTS(SELECT 1 FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=?2 AND o.cancelled=0)",params![usage,prosthesis]).map_err(err)?!=1{return Err("Imputation indisponible.".into());}
    super::costing::invalidate_cost_review(&tx,prosthesis).map_err(err)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Temps de ressource annulé',?2)",params![actor.username,format!("{prosthesis}/{usage}")]).map_err(err)?;
    tx.commit().map_err(err)
}
pub(super) fn resource_usage_on(c:&Connection,prosthesis:i64)->SqlResult<Vec<ResourceUsage>>{
    let mut q=c.prepare("SELECT id,resource_id,rate_id,kind,name,minutes,hourly_minor,amount_minor,description,datetime(created_at,'localtime') FROM resource_usage WHERE prosthesis_id=?1 AND voided=0 ORDER BY id DESC")?;
    let rows=q.query_map([prosthesis],|r|Ok(ResourceUsage{id:r.get(0)?,resource:r.get(1)?,rate:r.get(2)?,kind:r.get(3)?,name:r.get(4)?,minutes:r.get(5)?,hourly:r.get(6)?,amount:r.get(7)?,description:r.get(8)?,date:r.get(9)?}))?;rows.collect()
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn hourly_rates(){
        assert_eq!(calculate_resource_rate(&RateBasis::LabourBudget{annual_budget:120000000,productive_minutes:120000}).unwrap().hourly,60000);
        let b=RateBasis::MachineBudget{acquisition:600000000,residual:0,life_months:60,annual_maintenance:12000000,productive_minutes:120000,power_watts:1000,energy_kwh:500};
        assert_eq!(calculate_resource_rate(&b),Some(RateBreakdown{depreciation:60000,maintenance:6000,energy:500,hourly:66500}));
        assert!(calculate_resource_rate(&RateBasis::LabourBudget{annual_budget:100,productive_minutes:0}).is_none());
    }
}

pub fn set_cost_resource_active(path:&Path,actor:&Account,id:i64,active:bool)->Result<(),String>{
    let err=|e:rusqlite::Error|e.to_string();let mut c=super::open(path).map_err(err)?;let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;admin(&tx,actor)?;
    if tx.execute("UPDATE cost_resources SET active=?1 WHERE id=?2 AND active<>?1",params![active,id]).map_err(err)?!=1{return Err("Ressource indisponible ou statut inchangé.".into());}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Statut de ressource modifié',?2)",params![actor.username,format!("{id}: {active}")]).map_err(err)?;
    tx.commit().map_err(err)
}
pub fn resource_rate_basis(path:&Path,id:i64)->SqlResult<Option<RateBasis>>{
    let c=super::open(path)?;
    c.query_row("SELECT basis,hourly_minor,annual_budget_minor,productive_minutes,acquisition_minor,residual_minor,life_months,annual_maintenance_minor,power_watts,energy_kwh_minor FROM resource_rates WHERE resource_id=?1 ORDER BY id DESC LIMIT 1",[id],|r|{
        let basis:String=r.get(0)?;
        match basis.as_str(){
            "manual"=>Ok(RateBasis::Manual{hourly:r.get(1)?}),
            "labour_budget"=>Ok(RateBasis::LabourBudget{annual_budget:r.get(2)?,productive_minutes:r.get(3)?}),
            "machine_budget"=>Ok(RateBasis::MachineBudget{acquisition:r.get(4)?,residual:r.get(5)?,life_months:r.get(6)?,annual_maintenance:r.get(7)?,productive_minutes:r.get(3)?,power_watts:r.get(8)?,energy_kwh:r.get(9)?}),
            _=>Err(rusqlite::Error::InvalidQuery),
        }
    }).optional()
}
