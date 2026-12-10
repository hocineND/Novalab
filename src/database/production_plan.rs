//! Comprehensive planned costing, separate from agreed prices and actual accounting.
use rusqlite::{params,Connection,OptionalExtension,TransactionBehavior,Result as SqlResult};
use std::path::Path;
use crate::auth::{Account,Role};

pub(super) fn migrate(c:&Connection)->SqlResult<()>{
    c.execute_batch("CREATE TABLE overhead_rates(
        id INTEGER PRIMARY KEY,annual_minor INTEGER NOT NULL CHECK(annual_minor>=0),
        productive_minutes INTEGER NOT NULL CHECK(productive_minutes BETWEEN 1 AND 525600000),
        hourly_minor INTEGER NOT NULL CHECK(hourly_minor>=0),actor TEXT NOT NULL,
        created_at TEXT NOT NULL DEFAULT(datetime('now'))
    );
    CREATE TABLE production_recipe_revisions(
        id INTEGER PRIMARY KEY,kind TEXT NOT NULL,material TEXT NOT NULL,method TEXT NOT NULL,
        labour_complete INTEGER NOT NULL CHECK(labour_complete IN(0,1)),
        machine_complete INTEGER NOT NULL CHECK(machine_complete IN(0,1)),
        overhead_fixed_minutes INTEGER NOT NULL CHECK(overhead_fixed_minutes>=0),
        overhead_element_minutes INTEGER NOT NULL CHECK(overhead_element_minutes>=0),
        overhead_complete INTEGER NOT NULL CHECK(overhead_complete IN(0,1)),
        actor TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT(datetime('now'))
    );
    CREATE INDEX production_recipe_key ON production_recipe_revisions(kind,material,method,id);
    CREATE TABLE production_recipe_lines(
        revision_id INTEGER NOT NULL REFERENCES production_recipe_revisions(id),
        resource_id INTEGER NOT NULL REFERENCES cost_resources(id),
        fixed_minutes INTEGER NOT NULL CHECK(fixed_minutes>=0),
        element_minutes INTEGER NOT NULL CHECK(element_minutes>=0),
        CHECK(fixed_minutes>0 OR element_minutes>0),PRIMARY KEY(revision_id,resource_id)
    );
    CREATE TABLE production_estimates(
        id INTEGER PRIMARY KEY,prosthesis_id INTEGER NOT NULL REFERENCES prostheses(id) ON DELETE CASCADE,
        material_plan_id INTEGER REFERENCES prescription_material_plans(id),
        recipe_id INTEGER REFERENCES production_recipe_revisions(id),overhead_rate_id INTEGER REFERENCES overhead_rates(id),
        material_minor INTEGER CHECK(material_minor>=0),labour_minor INTEGER CHECK(labour_minor>=0),
        machine_minor INTEGER CHECK(machine_minor>=0),overhead_minor INTEGER CHECK(overhead_minor>=0),
        overhead_minutes INTEGER CHECK(overhead_minutes>=0),overhead_hourly INTEGER CHECK(overhead_hourly>=0),
        created_at TEXT NOT NULL DEFAULT(datetime('now'))
    );
    CREATE INDEX production_estimate_case ON production_estimates(prosthesis_id,id);
    CREATE TABLE production_estimate_lines(
        estimate_id INTEGER NOT NULL REFERENCES production_estimates(id) ON DELETE CASCADE,
        resource_id INTEGER NOT NULL REFERENCES cost_resources(id),rate_id INTEGER REFERENCES resource_rates(id),
        kind TEXT NOT NULL CHECK(kind IN('labour','machine')),name TEXT NOT NULL,
        minutes INTEGER NOT NULL CHECK(minutes>0),hourly_minor INTEGER CHECK(hourly_minor>=0),
        amount_minor INTEGER CHECK(amount_minor>=0),PRIMARY KEY(estimate_id,resource_id)
    );")
}
fn admin(c:&Connection,a:&Account)->Result<(),String>{
    if a.role!=Role::Admin||!c.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND role='admin' AND session_version=?2)",params![a.id,a.session_version],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())?{return Err("Accès administrateur requis.".into());}Ok(())
}
fn err(e:rusqlite::Error)->String{e.to_string()}
fn text_ok(s:&str)->bool{s.chars().count()<=160&&!s.chars().any(char::is_control)}
#[derive(Debug,Clone)]
pub struct PlannedResourceTime{pub resource:i64,pub fixed_minutes:i64,pub element_minutes:i64}
#[derive(Debug,Clone,Default)]
pub struct ProductionRecipe{
    pub labour_complete:bool,pub machine_complete:bool,pub overhead_complete:bool,
    pub overhead_fixed_minutes:i64,pub overhead_element_minutes:i64,pub resources:Vec<PlannedResourceTime>
}
#[derive(Debug,Clone)]
pub struct OverheadRate{pub id:i64,pub annual:i64,pub productive_minutes:i64,pub hourly:i64}
pub fn overhead_rate(path:&Path)->SqlResult<Option<OverheadRate>>{overhead_on(&super::open(path)?)}
fn overhead_on(c:&Connection)->SqlResult<Option<OverheadRate>>{
    c.query_row("SELECT id,annual_minor,productive_minutes,hourly_minor FROM overhead_rates ORDER BY id DESC LIMIT 1",[],|r|Ok(OverheadRate{id:r.get(0)?,annual:r.get(1)?,productive_minutes:r.get(2)?,hourly:r.get(3)?})).optional()
}
pub fn save_overhead_rate(path:&Path,a:&Account,annual:i64,productive_minutes:i64)->Result<i64,String>{
    if !(1..=525600000).contains(&productive_minutes){return Err("Capacité productive annuelle invalide.".into());}
    let hourly=super::proportional_cost(annual,60,productive_minutes).ok_or("Budget invalide.")?;
    let mut c=super::open(path).map_err(err)?;let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;admin(&tx,a)?;
    tx.execute("INSERT INTO overhead_rates(annual_minor,productive_minutes,hourly_minor,actor) VALUES(?1,?2,?3,?4)",params![annual,productive_minutes,hourly,a.username]).map_err(err)?;
    let id=tx.last_insert_rowid();tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Taux de charges indirectes enregistré',?2)",params![a.username,id.to_string()]).map_err(err)?;tx.commit().map_err(err)?;Ok(id)
}
fn minutes(fixed:i64,per:i64,n:i64)->Option<i64>{
    if fixed<0||per<0||!(1..=32).contains(&n){return None;}
    fixed.checked_add(per.checked_mul(n)?).filter(|v|*v<=10080)
}
pub fn save_production_recipe(path:&Path,a:&Account,kind:&str,material:&str,method:&str,recipe:&ProductionRecipe)->Result<i64,String>{
    if kind.trim().is_empty()||material.trim().is_empty()||![kind,material,method].iter().all(|s|text_ok(s))||recipe.resources.len()>100||minutes(recipe.overhead_fixed_minutes,recipe.overhead_element_minutes,32).is_none(){return Err("Modèle de production invalide.".into());}
    let mut c=super::open(path).map_err(err)?;let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;admin(&tx,a)?;
    tx.execute("INSERT INTO production_recipe_revisions(kind,material,method,labour_complete,machine_complete,overhead_fixed_minutes,overhead_element_minutes,overhead_complete,actor) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![kind.trim(),material.trim(),method.trim(),recipe.labour_complete,recipe.machine_complete,recipe.overhead_fixed_minutes,recipe.overhead_element_minutes,recipe.overhead_complete,a.username]).map_err(err)?;
    let id=tx.last_insert_rowid();
    for r in &recipe.resources{
        if minutes(r.fixed_minutes,r.element_minutes,32).filter(|v|*v>0).is_none()||!tx.query_row("SELECT EXISTS(SELECT 1 FROM cost_resources WHERE id=?1 AND active=1)",[r.resource],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Ressource ou durée invalide.".into());}
        tx.execute("INSERT INTO production_recipe_lines(revision_id,resource_id,fixed_minutes,element_minutes) VALUES(?1,?2,?3,?4)",params![id,r.resource,r.fixed_minutes,r.element_minutes]).map_err(err)?;
    }
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Modèle de production enregistré',?2)",params![a.username,id.to_string()]).map_err(err)?;tx.commit().map_err(err)?;Ok(id)
}
fn recipe_on(c:&Connection,kind:&str,material:&str,method:&str)->SqlResult<Option<(i64,ProductionRecipe)>>{
    let row=c.query_row("SELECT id,labour_complete,machine_complete,overhead_complete,overhead_fixed_minutes,overhead_element_minutes FROM production_recipe_revisions WHERE kind=?1 AND material=?2 AND method=?3 ORDER BY id DESC LIMIT 1",params![kind.trim(),material.trim(),method.trim()],|r|Ok((r.get::<_,i64>(0)?,ProductionRecipe{labour_complete:r.get(1)?,machine_complete:r.get(2)?,overhead_complete:r.get(3)?,overhead_fixed_minutes:r.get(4)?,overhead_element_minutes:r.get(5)?,resources:vec![]}))).optional()?;
    let Some((id,mut recipe))=row else{return Ok(None);};
    let mut q=c.prepare("SELECT resource_id,fixed_minutes,element_minutes FROM production_recipe_lines WHERE revision_id=?1 ORDER BY resource_id")?;
    recipe.resources=q.query_map([id],|r|Ok(PlannedResourceTime{resource:r.get(0)?,fixed_minutes:r.get(1)?,element_minutes:r.get(2)?}))?.collect::<SqlResult<Vec<_>>>()?;
    Ok(Some((id,recipe)))
}
pub fn production_recipe(path:&Path,kind:&str,material:&str,method:&str)->SqlResult<Option<(i64,ProductionRecipe)>>{recipe_on(&super::open(path)?,kind,material,method)}
#[derive(Debug,Clone)]
pub struct PlannedResourceCost{pub resource:i64,pub rate:Option<i64>,pub kind:String,pub name:String,pub minutes:i64,pub hourly:Option<i64>,pub amount:Option<i64>}
#[derive(Debug,Clone,Default)]
pub struct ProductionEstimate{
    pub id:i64,pub material_plan:Option<i64>,pub recipe:Option<i64>,pub overhead_rate:Option<i64>,
    pub material:Option<i64>,pub labour:Option<i64>,pub machine:Option<i64>,pub overhead:Option<i64>,
    pub overhead_minutes:Option<i64>,pub overhead_hourly:Option<i64>,pub lines:Vec<PlannedResourceCost>,pub date:String
}
impl ProductionEstimate{
    pub fn total(&self)->Option<i64>{self.material?.checked_add(self.labour?)?.checked_add(self.machine?)?.checked_add(self.overhead?)}
    pub fn known_subtotal(&self)->Option<i64>{[self.material,self.labour,self.machine,self.overhead].into_iter().flatten().try_fold(0i64,i64::checked_add)}
}
fn category(lines:&[PlannedResourceCost],kind:&str,complete:bool)->Option<i64>{
    if !complete{return None;}
    lines.iter().filter(|l|l.kind==kind).try_fold(0i64,|sum,l|sum.checked_add(l.amount?))
}
fn estimate_on(c:&Connection,kind:&str,material:&str,method:&str,n:i64,material_plan:Option<i64>,material_minor:Option<i64>)->SqlResult<ProductionEstimate>{
    let mut e=ProductionEstimate{material_plan,material:material_minor,..Default::default()};
    let Some((revision,recipe))=recipe_on(c,kind,material,method)? else{return Ok(e);};e.recipe=Some(revision);
    apply_recipe(c,&mut e,&recipe,n)?;
    Ok(e)
}
fn apply_recipe(c:&Connection,e:&mut ProductionEstimate,recipe:&ProductionRecipe,n:i64)->SqlResult<()>{
    if !(1..=32).contains(&n)||recipe.resources.len()>100{return Err(rusqlite::Error::InvalidQuery);}
    let mut seen=std::collections::BTreeSet::new();
    for line in &recipe.resources{
        if !seen.insert(line.resource){return Err(rusqlite::Error::InvalidQuery);}
        let (kind,name,active,rate,hourly):(String,String,bool,Option<i64>,Option<i64>)=c.query_row("SELECT r.kind,r.name,r.active,v.id,v.hourly_minor FROM cost_resources r LEFT JOIN resource_rates v ON v.id=(SELECT MAX(id) FROM resource_rates WHERE resource_id=r.id) WHERE r.id=?1",[line.resource],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
        let time=minutes(line.fixed_minutes,line.element_minutes,n).filter(|n|*n>0).ok_or(rusqlite::Error::InvalidQuery)?;
        let amount=if active{hourly.and_then(|h|super::proportional_cost(h,time,60))}else{None};
        e.lines.push(PlannedResourceCost{resource:line.resource,rate,kind,name,minutes:time,hourly,amount});
    }
    e.labour=category(&e.lines,"labour",recipe.labour_complete);e.machine=category(&e.lines,"machine",recipe.machine_complete);
    if recipe.overhead_complete{
        let time=minutes(recipe.overhead_fixed_minutes,recipe.overhead_element_minutes,n).ok_or(rusqlite::Error::InvalidQuery)?;
        e.overhead_minutes=Some(time);
        if time==0{e.overhead=Some(0);}else if let Some(rate)=overhead_on(c)?{e.overhead_rate=Some(rate.id);e.overhead_hourly=Some(rate.hourly);e.overhead=super::proportional_cost(rate.hourly,time,60);}
    }
    Ok(())
}
/// Draft simulation: no database writes, no reservation, saved overhead rate only.
pub fn preview_production_recipe(path:&Path,kind:&str,material:&str,method:&str,n:i64,recipe:&ProductionRecipe)->Result<ProductionEstimate,String>{
    if !(1..=32).contains(&n){return Err("Nombre d’éléments invalide.".into());}
    let mut c=super::open(path).map_err(err)?;let tx=c.transaction().map_err(err)?;
    let material=super::material_plan::material_estimate_on(&tx,kind,material,method,n)?.and_then(|v|v.complete());
    let mut estimate=ProductionEstimate{material,..Default::default()};
    apply_recipe(&tx,&mut estimate,recipe,n).map_err(err)?;Ok(estimate)
}
/// Simulate the current material draft with the saved production recipe for
/// the exact local restoration/material/method. No writes or fallback.
pub fn preview_combined_recipe(path:&Path,kind:&str,material:&str,method:&str,n:i64,lines:&[super::RecipeLine])->Result<(super::MaterialEstimate,ProductionEstimate),String>{
    let mut c=super::open(path).map_err(err)?;let tx=c.transaction().map_err(err)?;
    let materials=super::material_plan::estimate_draft_on(&tx,lines,n)?;
    let estimate=estimate_on(&tx,kind,material,method,n,None,materials.complete()).map_err(err)?;
    Ok((materials,estimate))
}
pub(super) fn snapshot_production_estimate(c:&Connection,prosthesis:i64,kind:&str,material:&str,method:&str,teeth:&str)->SqlResult<()>{
    let plan=super::material_plan::prescription_material_plan_on(c,prosthesis)?;
    let material_minor=plan.as_ref().filter(|p|p.status=="estimated").and_then(|p|p.subtotal);
    let n=crate::dental_catalogue::selected_teeth(teeth).len() as i64;
    let e=estimate_on(c,kind,material,method,n,plan.as_ref().map(|p|p.id),material_minor)?;
    c.execute("INSERT INTO production_estimates(prosthesis_id,material_plan_id,recipe_id,overhead_rate_id,material_minor,labour_minor,machine_minor,overhead_minor,overhead_minutes,overhead_hourly) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",params![prosthesis,e.material_plan,e.recipe,e.overhead_rate,e.material,e.labour,e.machine,e.overhead,e.overhead_minutes,e.overhead_hourly])?;
    let id=c.last_insert_rowid();
    for l in e.lines{c.execute("INSERT INTO production_estimate_lines(estimate_id,resource_id,rate_id,kind,name,minutes,hourly_minor,amount_minor) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![id,l.resource,l.rate,l.kind,l.name,l.minutes,l.hourly,l.amount])?;}
    Ok(())
}
pub(super) fn production_estimate_on(c:&Connection,id:i64)->SqlResult<Option<ProductionEstimate>>{
    let e=c.query_row("SELECT id,material_plan_id,recipe_id,overhead_rate_id,material_minor,labour_minor,machine_minor,overhead_minor,overhead_minutes,overhead_hourly,datetime(created_at,'localtime') FROM production_estimates WHERE prosthesis_id=?1 ORDER BY id DESC LIMIT 1",[id],|r|Ok(ProductionEstimate{id:r.get(0)?,material_plan:r.get(1)?,recipe:r.get(2)?,overhead_rate:r.get(3)?,material:r.get(4)?,labour:r.get(5)?,machine:r.get(6)?,overhead:r.get(7)?,overhead_minutes:r.get(8)?,overhead_hourly:r.get(9)?,date:r.get(10)?,lines:vec![]})).optional()?;
    let Some(mut e)=e else{return Ok(None);};let mut q=c.prepare("SELECT resource_id,rate_id,kind,name,minutes,hourly_minor,amount_minor FROM production_estimate_lines WHERE estimate_id=?1 ORDER BY resource_id")?;
    e.lines=q.query_map([e.id],|r|Ok(PlannedResourceCost{resource:r.get(0)?,rate:r.get(1)?,kind:r.get(2)?,name:r.get(3)?,minutes:r.get(4)?,hourly:r.get(5)?,amount:r.get(6)?}))?.collect::<SqlResult<Vec<_>>>()?;
    Ok(Some(e))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn combined_draft_uses_exact_saved_recipe_and_preserves_stock(){
        let path=std::env::temp_dir().join(format!("novalab-combined-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        super::super::initialize(&path).unwrap();
        crate::auth::create(&path,None,"admin","Test-only-password-123",Role::Admin).unwrap();
        let a=crate::auth::login(&path,"admin","Test-only-password-123").unwrap();
        super::super::add_stock_item(&path,"Fixture gypsum","g",0).unwrap();
        let item=super::super::stock_items(&path).unwrap()[0].id;
        super::super::add_stock_lot(&path,item,"LOT","").unwrap();let lot=super::super::stock_lots(&path,item).unwrap()[0].id;
        super::super::move_stock(&path,lot,10000,"Fixture",None).unwrap();
        super::super::set_lot_cost(&path,lot,100,"admin").unwrap();
        let labour=super::super::create_cost_resource(&path,&a,"labour","Fixture labour",None).unwrap();
        let machine=super::super::create_cost_resource(&path,&a,"machine","Fixture machine",None).unwrap();
        super::super::save_resource_rate(&path,&a,labour,&super::super::RateBasis::Manual{hourly:600}).unwrap();
        super::super::save_resource_rate(&path,&a,machine,&super::super::RateBasis::Manual{hourly:1200}).unwrap();
        save_overhead_rate(&path,&a,6000,600).unwrap();
        let recipe=ProductionRecipe{labour_complete:true,machine_complete:true,overhead_complete:true,overhead_fixed_minutes:10,overhead_element_minutes:0,resources:vec![PlannedResourceTime{resource:labour,fixed_minutes:10,element_minutes:10},PlannedResourceTime{resource:machine,fixed_minutes:0,element_minutes:5}]};
        let revision=save_production_recipe(&path,&a,"Couronne","Fixture","CAD",&recipe).unwrap();
        let lines=[super::super::RecipeLine{item,quantity:2000,per_element:true,waste_bps:0}];
        let (m,e)=preview_combined_recipe(&path,"Couronne","Fixture","CAD",2,&lines).unwrap();
        assert_eq!(m.complete(),Some(400));assert_eq!(e.recipe,Some(revision));
        assert_eq!((e.material,e.labour,e.machine,e.overhead,e.total()),(Some(400),Some(300),Some(200),Some(100),Some(1000)));
        assert_eq!(preview_combined_recipe(&path,"Couronne","Fixture","Other",2,&lines).unwrap().1.total(),None);
        assert_eq!(preview_combined_recipe(&path,"Couronne","Fixture","CAD",6,&lines).unwrap().1.total(),None);
        assert!(super::super::material_recipe(&path,"Couronne","Fixture","CAD").unwrap().is_none());
        assert_eq!(super::super::stock_lots(&path,item).unwrap()[0].balance,10000);
        std::fs::remove_file(path).unwrap();
    }
    #[test]fn complete_means_explicit_components(){
        let mut e=ProductionEstimate{material:Some(100),labour:Some(200),machine:Some(0),..Default::default()};
        assert_eq!(e.total(),None);assert_eq!(e.known_subtotal(),Some(300));e.overhead=Some(50);assert_eq!(e.total(),Some(350));
        assert_eq!(minutes(10,20,3),Some(70));assert_eq!(minutes(0,0,1),Some(0));assert_eq!(minutes(10,10080,32),None);
        assert_eq!(category(&[],"machine",false),None);assert_eq!(category(&[],"machine",true),Some(0));
    }
}

pub(super) fn migrate_actual_overhead(c:&Connection)->SqlResult<()>{
    c.execute_batch("CREATE TABLE actual_overhead_allocations(
        id INTEGER PRIMARY KEY,prosthesis_id INTEGER NOT NULL REFERENCES prostheses(id),
        rate_id INTEGER REFERENCES overhead_rates(id),minutes INTEGER NOT NULL CHECK(minutes BETWEEN 0 AND 10080),
        hourly_minor INTEGER CHECK(hourly_minor>=0),amount_minor INTEGER NOT NULL CHECK(amount_minor>=0),
        reason TEXT NOT NULL,actor TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT(datetime('now')),
        voided INTEGER NOT NULL DEFAULT 0 CHECK(voided IN(0,1)),
        CHECK((minutes=0 AND amount_minor=0 AND rate_id IS NULL AND hourly_minor IS NULL) OR
              (minutes>0 AND rate_id IS NOT NULL AND hourly_minor IS NOT NULL))
    );
    CREATE UNIQUE INDEX actual_overhead_active ON actual_overhead_allocations(prosthesis_id) WHERE voided=0;")
}
#[derive(Debug,Clone)]
pub struct ActualOverhead{pub id:i64,pub rate:Option<i64>,pub minutes:i64,pub hourly:Option<i64>,pub amount:i64,pub reason:String}
pub(super) fn actual_overhead_on(c:&Connection,id:i64)->SqlResult<Option<ActualOverhead>>{
    c.query_row("SELECT id,rate_id,minutes,hourly_minor,amount_minor,reason FROM actual_overhead_allocations WHERE prosthesis_id=?1 AND voided=0",[id],|r|Ok(ActualOverhead{id:r.get(0)?,rate:r.get(1)?,minutes:r.get(2)?,hourly:r.get(3)?,amount:r.get(4)?,reason:r.get(5)?})).optional()
}
/// Explicit replacement creates a new revision. Zero minutes requires a reason just like a positive allocation.
pub fn record_actual_overhead(path:&Path,a:&Account,id:i64,expected_previous:Option<i64>,expected_rate:Option<i64>,minutes:i64,reason:&str)->Result<(),String>{
    let reason=reason.trim();
    if !(0..=10080).contains(&minutes)||reason.is_empty()||reason.chars().count()>250||reason.chars().any(char::is_control){return Err("Durée ou justificatif invalide.".into());}
    let mut c=super::open(path).map_err(err)?;let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;admin(&tx,a)?;
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=?1 AND o.cancelled=0)",[id],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Prothèse indisponible.".into());}
    let previous=actual_overhead_on(&tx,id).map_err(err)?.map(|v|v.id);
    if previous!=expected_previous{return Err("Imputation modifiée : rechargez le dossier.".into());}
    let (rate,hourly,amount)=if minutes==0{(None,None,0)}else{
        let r=overhead_on(&tx).map_err(err)?.ok_or("Configurez le taux de charges indirectes.")?;
        if expected_rate!=Some(r.id){return Err("Taux modifié : rechargez le dossier.".into());}
        (Some(r.id),Some(r.hourly),super::proportional_cost(r.hourly,minutes,60).ok_or("Coût hors limites.")?)
    };
    tx.execute("UPDATE actual_overhead_allocations SET voided=1 WHERE prosthesis_id=?1 AND voided=0",[id]).map_err(err)?;
    tx.execute("INSERT INTO actual_overhead_allocations(prosthesis_id,rate_id,minutes,hourly_minor,amount_minor,reason,actor) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![id,rate,minutes,hourly,amount,reason,a.username]).map_err(err)?;
    super::costing::invalidate_cost_review(&tx,id).map_err(err)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Charges indirectes imputées',?2)",params![a.username,id.to_string()]).map_err(err)?;
    tx.commit().map_err(err)
}
