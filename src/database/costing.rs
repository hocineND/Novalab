//! Recorded production costs; all currency values are integer centimes.
use rusqlite::{params,Connection,Result as SqlResult};
use std::path::Path;
use super::open;

#[derive(Debug,Clone)]
pub struct CostEntry{pub id:i64,pub category:String,pub description:String,pub minutes:Option<i64>,pub amount:i64}
#[derive(Debug,Clone,Default)]
pub struct RecordedCost{pub overhead:Option<super::ActualOverhead>,pub production_estimate:Option<super::ProductionEstimate>,pub material_variance:Option<MaterialVariance>,pub material_plan:Option<super::PrescriptionMaterialPlan>,pub material:i64,pub labour:i64,pub machine:i64,pub resources:Vec<super::ResourceUsage>,pub other:i64,pub unknown_material:i64,pub reviewed:bool,pub entries:Vec<CostEntry>,pub materials:Vec<MaterialCostLine>}
impl RecordedCost{
    pub fn total(&self)->Option<i64>{self.material.checked_add(self.labour)?.checked_add(self.machine)?.checked_add(self.other)?.checked_add(self.overhead.as_ref().map(|o|o.amount).unwrap_or(0))}
    pub fn full_actual(&self)->Option<i64>{if self.reviewed&&self.unknown_material==0&&self.overhead.is_some(){self.total()}else{None}}
    pub fn full_variance(&self)->Option<i64>{self.full_actual()?.checked_sub(self.production_estimate.as_ref()?.total()?)}
    pub fn complete(&self)->Option<i64>{self.full_actual()}
    pub fn can_review(&self)->bool{self.unknown_material==0&&self.overhead.is_some()&&self.total().is_some()}
}
// Round half up using a wide integer, rejecting overflow and invalid values.
pub fn proportional_cost(rate:i64,quantity:i64,divisor:i64)->Option<i64>{
    if rate<0||quantity<0||divisor<=0{return None;}
    i64::try_from((i128::from(rate)*i128::from(quantity)+i128::from(divisor)/2)/i128::from(divisor)).ok()
}
fn active(c:&Connection,id:i64)->SqlResult<()>{
    if !c.query_row("SELECT EXISTS(SELECT 1 FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=?1 AND o.cancelled=0)",[id],|r|r.get::<_,bool>(0))?{return Err(rusqlite::Error::InvalidQuery);}
    Ok(())
}
pub(crate) fn invalidate_cost_review(c:&Connection,id:i64)->SqlResult<()>{
    c.execute("DELETE FROM production_cost_review WHERE prosthesis_id=?1",[id])?;Ok(())
}
pub fn recorded_cost(path:&Path,id:i64)->SqlResult<RecordedCost>{recorded_cost_on(&open(path)?,id)}
pub(crate) fn recorded_cost_on(c:&Connection,id:i64)->SqlResult<RecordedCost>{
    let (material,unknown_material):(i64,i64)=c.query_row("SELECT COALESCE(SUM(consumption_cost_minor),0),COUNT(*)-COUNT(consumption_cost_minor) FROM stock_movements WHERE prosthesis_id=?1 AND delta<0",[id],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let (labour,other):(i64,i64)=c.query_row("SELECT COALESCE(SUM(CASE WHEN category='labour' THEN amount_minor ELSE 0 END),0),COALESCE(SUM(CASE WHEN category='other' THEN amount_minor ELSE 0 END),0) FROM production_cost_entries WHERE prosthesis_id=?1 AND voided=0",[id],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let reviewed=c.query_row("SELECT EXISTS(SELECT 1 FROM production_cost_review r JOIN prostheses p ON p.id=r.prosthesis_id JOIN orders o ON o.id=p.order_id WHERE r.prosthesis_id=?1 AND p.stage='livree' AND o.cancelled=0)",[id],|r|r.get(0))?;
    let mut s=c.prepare("SELECT id,category,description,minutes,amount_minor FROM production_cost_entries WHERE prosthesis_id=?1 AND voided=0 ORDER BY id DESC")?;
    let entries=s.query_map([id],|r|Ok(CostEntry{id:r.get(0)?,category:r.get(1)?,description:r.get(2)?,minutes:r.get(3)?,amount:r.get(4)?}))?.collect::<SqlResult<Vec<_>>>()?;
    let mut q=c.prepare("SELECT m.id,i.name,i.unit,l.batch,-m.delta,m.consumption_cost_minor,datetime(m.changed_at,'localtime') FROM stock_movements m JOIN stock_lots l ON l.id=m.lot_id JOIN stock_items i ON i.id=l.item_id WHERE m.prosthesis_id=?1 AND m.delta<0 ORDER BY m.id DESC")?;
    let materials=q.query_map([id],|r|Ok(MaterialCostLine{id:r.get(0)?,name:r.get(1)?,unit:r.get(2)?,batch:r.get(3)?,quantity:r.get(4)?,amount:r.get(5)?,date:r.get(6)?}))?.collect::<SqlResult<Vec<_>>>()?;
    let resources=super::resource_cost::resource_usage_on(c,id)?;
    let (labour,machine)=resources.iter().try_fold((labour,0i64),|(l,m),r|if r.kind=="labour"{Some((l.checked_add(r.amount)?,m))}else{Some((l,m.checked_add(r.amount)?))}).ok_or(rusqlite::Error::InvalidQuery)?;
    let material_plan=super::material_plan::prescription_material_plan_on(c,id)?;
    let material_variance=match material_plan.as_ref().filter(|p|matches!(p.status.as_str(),"estimated"|"incomplete")){
        Some(plan)=>Some(material_variance_on(c,id,plan,reviewed)?),
        None=>None,
    };
    Ok(RecordedCost{overhead:super::production_plan::actual_overhead_on(c,id)?,production_estimate:super::production_plan::production_estimate_on(c,id)?,material_variance,material_plan,material,labour,machine,resources,other,unknown_material,reviewed,entries,materials})
}
pub fn add_recorded_cost(path:&Path,id:i64,description:&str,minutes:Option<i64>,rate_or_amount:i64,actor:&str)->SqlResult<()>{
    if description.trim().is_empty()||description.chars().count()>250||description.chars().any(char::is_control)||rate_or_amount<0||minutes.is_some_and(|m|m<=0||m>10080){return Err(rusqlite::Error::InvalidQuery);}
    let (category,amount)=match minutes{Some(m)=>("labour",proportional_cost(rate_or_amount,m,60).ok_or(rusqlite::Error::InvalidQuery)?),None=>("other",rate_or_amount)};
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    active(&tx,id)?;
    tx.execute("INSERT INTO production_cost_entries(prosthesis_id,category,description,minutes,hourly_rate_minor,amount_minor,actor) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![id,category,description.trim(),minutes,minutes.map(|_|rate_or_amount),amount,actor])?;
    invalidate_cost_review(&tx,id)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Coût de production enregistré',?2)",params![actor,id.to_string()])?;
    tx.commit()
}
pub fn void_recorded_cost(path:&Path,id:i64,entry:i64,actor:&str)->SqlResult<()>{
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    active(&tx,id)?;
    if tx.execute("UPDATE production_cost_entries SET voided=1 WHERE id=?1 AND prosthesis_id=?2 AND voided=0",params![entry,id])?!=1{return Err(rusqlite::Error::InvalidQuery);}
    invalidate_cost_review(&tx,id)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Coût de production annulé',?2)",params![actor,format!("{id}/{entry}")])?;
    tx.commit()
}
pub fn review_recorded_cost(path:&Path,id:i64,actor:&str)->SqlResult<()>{
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    active(&tx,id)?;
    let stage:String=tx.query_row("SELECT stage FROM prostheses WHERE id=?1",[id],|r|r.get(0))?;
    let cost=recorded_cost_on(&tx,id)?;
    if stage!="livree"||!cost.can_review(){return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("INSERT INTO production_cost_review(prosthesis_id,actor) VALUES(?1,?2) ON CONFLICT(prosthesis_id) DO UPDATE SET actor=excluded.actor,reviewed_at=datetime('now')",params![id,actor])?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Coût de production vérifié',?2)",params![actor,id.to_string()])?;
    tx.commit()
}
#[cfg(test)]mod tests{use super::*;#[test]fn centime_rounding(){assert_eq!(proportional_cost(10000,500,1000),Some(5000));assert_eq!(proportional_cost(10000,45,60),Some(7500));assert_eq!(proportional_cost(1,1,2),Some(1));assert_eq!(proportional_cost(i64::MAX,2,1),None);assert_eq!(proportional_cost(-1,1,1),None);}}


#[derive(Debug,Clone)]
pub struct MaterialCostLine{pub id:i64,pub name:String,pub unit:String,pub batch:String,pub quantity:i64,pub amount:Option<i64>,pub date:String}

/// Explicitly resolve a missing historical amount, never rewrite a known
/// acquisition snapshot or silently use today's lot rate.
pub fn resolve_material_cost(path:&Path,actor:&crate::auth::Account,prosthesis:i64,movement:i64,amount:i64,reason:&str)->Result<(),String>{
    let err=|e:rusqlite::Error|e.to_string();
    let reason=reason.trim();
    if amount<0||reason.is_empty()||reason.chars().count()>250||reason.chars().any(char::is_control)||actor.role!=crate::auth::Role::Admin{return Err("Montant positif ou nul, justificatif et accès administrateur requis.".into());}
    let mut c=open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND role='admin' AND session_version=?2)",params![actor.id,actor.session_version],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Session expirée.".into());}
    active(&tx,prosthesis).map_err(err)?;
    if tx.execute("UPDATE stock_movements SET consumption_cost_minor=?1 WHERE id=?2 AND prosthesis_id=?3 AND delta<0 AND consumption_cost_minor IS NULL",params![amount,movement,prosthesis]).map_err(err)?!=1{return Err("Consommation inconnue ou coût déjà renseigné.".into());}
    tx.execute("INSERT INTO material_cost_resolutions(movement_id,amount_minor,reason,actor) VALUES(?1,?2,?3,?4)",params![movement,amount,reason,actor.username]).map_err(err)?;
    invalidate_cost_review(&tx,prosthesis).map_err(err)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Coût matière historique documenté',?2)",params![actor.username,format!("prothèse #{prosthesis}, mouvement #{movement}")]).map_err(err)?;
    tx.commit().map_err(err)
}

#[derive(Debug,Clone)]
pub struct HistoricalCost{pub id:i64,pub kind:String,pub material:String,pub elements:usize,pub amount:i64}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct CostBenchmark{pub median:i64,pub low:i64,pub high:i64,pub samples:usize}
/// Bounded, recent, reviewed cases only. All costs remain in integer centimes.
pub fn historical_costs(path:&Path)->SqlResult<Vec<HistoricalCost>>{
    let c=open(path)?;
    let mut q=c.prepare("WITH eligible AS (
        SELECT p.id,p.kind,p.material,p.tooth_numbers,r.reviewed_at
        FROM production_cost_review r JOIN prostheses p ON p.id=r.prosthesis_id JOIN orders o ON o.id=p.order_id
        WHERE p.stage='livree' AND o.cancelled=0 AND EXISTS(SELECT 1 FROM actual_overhead_allocations oh WHERE oh.prosthesis_id=p.id AND oh.voided=0) AND NOT EXISTS(SELECT 1 FROM stock_movements m WHERE m.prosthesis_id=p.id AND m.delta<0 AND m.consumption_cost_minor IS NULL) ORDER BY r.reviewed_at DESC,p.id DESC LIMIT 2000
    ), material AS (
        SELECT m.prosthesis_id,COALESCE(SUM(m.consumption_cost_minor),0) AS total,COUNT(*)-COUNT(m.consumption_cost_minor) AS unknown
        FROM stock_movements m JOIN eligible e ON e.id=m.prosthesis_id WHERE m.delta<0 GROUP BY m.prosthesis_id
    ), labour AS (
        SELECT c.prosthesis_id,SUM(c.amount_minor) AS total FROM (
            SELECT prosthesis_id,amount_minor FROM production_cost_entries WHERE voided=0
            UNION ALL SELECT prosthesis_id,amount_minor FROM resource_usage WHERE voided=0
            UNION ALL SELECT prosthesis_id,amount_minor FROM actual_overhead_allocations WHERE voided=0
        ) c JOIN eligible e ON e.id=c.prosthesis_id GROUP BY c.prosthesis_id
    )
    SELECT e.id,e.kind,e.material,e.tooth_numbers,COALESCE(m.total,0),COALESCE(l.total,0) FROM eligible e
    LEFT JOIN material m ON m.prosthesis_id=e.id LEFT JOIN labour l ON l.prosthesis_id=e.id
    WHERE COALESCE(m.unknown,0)=0 ORDER BY e.reviewed_at DESC,e.id DESC")?;
    let rows=q.query_map([],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,i64>(4)?,r.get::<_,i64>(5)?)))?;
    let mut result=Vec::new();
    for row in rows{
        let (id,kind,material,teeth,m,l)=row?;
        if super::fdi_valid(&teeth){
            let elements=crate::dental_catalogue::selected_teeth(&teeth).len();
            if elements>0{result.push(HistoricalCost{id,kind,material,elements,amount:m.checked_add(l).ok_or(rusqlite::Error::InvalidQuery)?});}
        }
    }
    Ok(result)
}
/// Median avoids one unusually expensive case dominating the estimate. No
/// extrapolation across restoration type, material or FDI element count.
pub fn cost_benchmark(history:&[HistoricalCost],kind:&str,material:&str,teeth:&str,exclude:Option<i64>)->Option<CostBenchmark>{
    if !super::fdi_valid(teeth){return None;}
    let elements=crate::dental_catalogue::selected_teeth(teeth).len();
    if elements==0{return None;}
    let mut values:Vec<_>=history.iter().filter(|h|Some(h.id)!=exclude&&h.kind==kind.trim()&&h.material==material.trim()&&h.elements==elements&&h.amount>=0).take(30).map(|h|h.amount).collect();
    if values.len()<3{return None;}
    values.sort_unstable();
    let n=values.len();
    let median=if n%2==1{values[n/2]}else{i64::try_from((i128::from(values[n/2-1])+i128::from(values[n/2])+1)/2).ok()?};
    Some(CostBenchmark{median,low:values[0],high:values[n-1],samples:n})
}
#[cfg(test)]mod benchmark_tests{
    use super::*;
    #[test]fn median_is_bounded_and_matches_only_comparable_cases(){
        let mut h:Vec<_>=[100,200,300,10000].into_iter().enumerate().map(|(i,amount)|HistoricalCost{id:i as i64+1,kind:"Couronne".into(),material:"Zircone".into(),elements:1,amount}).collect();
        h.push(HistoricalCost{id:9,kind:"Couronne".into(),material:"Zircone".into(),elements:2,amount:90000});
        assert_eq!(cost_benchmark(&h,"Couronne","Zircone","11",None),Some(CostBenchmark{median:250,low:100,high:10000,samples:4}));
        assert_eq!(cost_benchmark(&h,"Couronne","Zircone","11",Some(4)).unwrap().median,200);
        assert!(cost_benchmark(&h,"Couronne","Résine","11",None).is_none());
        assert!(cost_benchmark(&h[..2],"Couronne","Zircone","11",None).is_none());
    }
}

/// Quantities are in thousandths of the stock unit; monetary values in centimes.
#[derive(Debug,Clone)]
pub struct MaterialVarianceLine{
    pub item:i64,pub name:String,pub unit:String,pub actual_unit:String,
    pub planned_quantity:Option<i64>,pub actual_quantity:i64,
    pub planned_amount:Option<i64>,pub actual_amount:Option<i64>,pub unknown_movements:i64,
}
impl MaterialVarianceLine{
    pub fn quantity_delta(&self)->Option<i64>{
        if self.unit!=self.actual_unit{return None;}
        self.actual_quantity.checked_sub(self.planned_quantity.unwrap_or(0))
    }
    pub fn cost_delta(&self)->Option<i64>{
        if self.unit!=self.actual_unit{return None;}
        self.actual_amount?.checked_sub(if self.planned_quantity.is_some(){self.planned_amount?}else{0})
    }
}
#[derive(Debug,Clone)]
pub struct MaterialVariance{
    pub lines:Vec<MaterialVarianceLine>,pub reviewed:bool,pub total_delta:Option<i64>,
}
fn material_variance_on(c:&Connection,id:i64,plan:&super::PrescriptionMaterialPlan,reviewed:bool)->SqlResult<MaterialVariance>{
    // Aggregate by immutable stock item identity, not display name or unit.
    // Unknown movement costs poison the item total; zero recorded movements is distinct.
    let mut actual=c.prepare("SELECT i.id,i.name,i.unit,SUM(-m.delta),COALESCE(SUM(m.consumption_cost_minor),0),COUNT(*)-COUNT(m.consumption_cost_minor) FROM stock_movements m JOIN stock_lots l ON l.id=m.lot_id JOIN stock_items i ON i.id=l.item_id WHERE m.prosthesis_id=?1 AND m.delta<0 GROUP BY i.id,i.name,i.unit")?;
    let rows=actual.query_map([id],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,i64>(3)?,r.get::<_,i64>(4)?,r.get::<_,i64>(5)?)))?;
    let mut lines=std::collections::BTreeMap::new();
    for p in &plan.lines{
        lines.insert(p.item,MaterialVarianceLine{item:p.item,name:p.name.clone(),unit:p.unit.clone(),actual_unit:p.unit.clone(),planned_quantity:Some(p.quantity),actual_quantity:0,planned_amount:p.amount,actual_amount:Some(0),unknown_movements:0});
    }
    for row in rows{
        let (item,name,unit,quantity,amount,unknown)=row?;
        let line=lines.entry(item).or_insert_with(||MaterialVarianceLine{item,name,unit:unit.clone(),actual_unit:unit.clone(),planned_quantity:None,actual_quantity:0,planned_amount:None,actual_amount:Some(0),unknown_movements:0});
        line.actual_unit=unit;line.actual_quantity=quantity;line.actual_amount=(unknown==0).then_some(amount);line.unknown_movements=unknown;
    }
    let lines:Vec<_>=lines.into_values().collect();
    // In-progress quantities are not savings. Only reviewed cases receive a final aggregate delta.
    let total_delta=if reviewed&&plan.status=="estimated"{
        lines.iter().try_fold(0i64,|sum,l|sum.checked_add(l.cost_delta()?))
    }else{None};
    Ok(MaterialVariance{lines,reviewed,total_delta})
}
#[cfg(test)]mod variance_tests{
    use super::*;
    #[test]fn unknown_and_unplanned(){
        let mut l=MaterialVarianceLine{item:1,name:"Test".into(),unit:"g".into(),actual_unit:"g".into(),planned_quantity:Some(2000),actual_quantity:2500,planned_amount:Some(100),actual_amount:Some(130),unknown_movements:0};
        assert_eq!(l.quantity_delta(),Some(500));assert_eq!(l.cost_delta(),Some(30));
        l.actual_amount=None;assert_eq!(l.cost_delta(),None);
        l.actual_amount=Some(130);l.planned_amount=None;assert_eq!(l.cost_delta(),None);
        l.planned_quantity=None;assert_eq!(l.cost_delta(),Some(130));assert_eq!(l.quantity_delta(),Some(2500));
        l.actual_unit="mL".into();assert_eq!(l.quantity_delta(),None);assert_eq!(l.cost_delta(),None);
    }
}

#[cfg(test)]mod full_cost_tests{
    use super::*;
    #[test]fn legacy_review_is_not_complete_without_overhead(){
        let mut c=RecordedCost{reviewed:true,material:100,labour:200,machine:300,other:50,..Default::default()};
        assert_eq!(c.total(),Some(650));assert_eq!(c.complete(),None);assert!(!c.can_review());
        c.overhead=Some(super::super::ActualOverhead{id:1,rate:None,minutes:0,hourly:None,amount:0,reason:"Sans charges".into()});
        assert_eq!(c.complete(),Some(650));assert!(c.can_review());
        c.unknown_material=1;assert_eq!(c.complete(),None);assert!(!c.can_review());
        c.unknown_material=0;c.reviewed=false;assert_eq!(c.complete(),None);assert!(c.can_review());
        c.material=i64::MAX;assert!(!c.can_review());
    }
}
