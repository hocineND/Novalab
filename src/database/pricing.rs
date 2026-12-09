//! Explicit tariff units, checked integer-centime arithmetic, no invented prices.
use rusqlite::{params,OptionalExtension,Connection,Result as SqlResult};
use std::path::Path;
use super::{open,CatalogueItem,ClientPrice};

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct TariffRule{pub min:u8,pub max:u8,pub sides:String,pub groups:String,pub price:i64}
impl TariffRule{
    pub fn label(&self)->String{
        format!("{}–{} dent(s) · {} · {}",self.min,self.max,match self.sides.as_str(){"unilateral"=>"Unilatéral","bilateral"=>"Bilatéral",_=>"Tous côtés"},match self.groups.as_str(){"contiguous"=>"Un groupe contigu","separate"=>"Groupes séparés",_=>"Tous groupes"})
    }
    fn valid(&self)->bool{self.min>=1&&self.max>=self.min&&self.max<=32&&self.price>=0&&matches!(self.sides.as_str(),"any"|"unilateral"|"bilateral")&&matches!(self.groups.as_str(),"any"|"contiguous"|"separate")}
}
fn intersects(a:&str,b:&str)->bool{a=="any"||b=="any"||a==b}
pub fn rules_valid(rules:&[TariffRule])->bool{
    rules.len()<=128&&rules.iter().all(TariffRule::valid)&&rules.iter().enumerate().all(|(i,a)|rules.iter().skip(i+1).all(|b|a.max<b.min||b.max<a.min||!intersects(&a.sides,&b.sides)||!intersects(&a.groups,&b.groups)))
}
pub fn rule_price(rules:&[TariffRule],teeth:&str)->Option<i64>{
    let c=crate::dental_catalogue::tooth_configuration(teeth)?;
    // A side classification for a single arch only. Do not silently combine two arches.
    let side=if c.upper>0&&c.lower>0{return None;}else if c.upper_bilateral||c.lower_bilateral{"bilateral"}else{"unilateral"};
    let groups=if c.groups==1{"contiguous"}else{"separate"};
    let mut matches=rules.iter().filter(|r|r.min as usize<=c.count&&c.count<=r.max as usize&&intersects(&r.sides,side)&&intersects(&r.groups,groups));
    let price=matches.next()?.price;
    if matches.next().is_some(){None}else{Some(price)}
}
pub(super) fn load_rules(c:&Connection,id:i64)->SqlResult<Vec<TariffRule>>{
    let mut q=c.prepare("SELECT min_teeth,max_teeth,sides,groups,price_minor FROM catalogue_rules WHERE catalogue_id=?1 ORDER BY min_teeth,max_teeth,sides,groups")?;
    let rows=q.query_map([id],|r|Ok(TariffRule{min:r.get(0)?,max:r.get(1)?,sides:r.get(2)?,groups:r.get(3)?,price:r.get(4)?}))?;
    rows.collect()
}
fn snapshot(rules:&[TariffRule])->String{
    serde_json::Value::Array(rules.iter().map(|r|serde_json::json!({"min":r.min,"max":r.max,"sides":r.sides,"groups":r.groups,"price_minor":r.price})).collect()).to_string()
}
pub fn save_rules(path:&Path,id:i64,rules:&[TariffRule],actor:&str,reason:&str)->SqlResult<()>{
    if !rules_valid(rules)||reason.trim().is_empty()||reason.chars().count()>250{return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (kind,material,per):(String,String,bool)=tx.query_row("SELECT kind,material,per_element FROM catalogue WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    // Negotiated per-item prices cannot represent graduated schedules.
    if !rules.is_empty()&&(per||tx.query_row("SELECT EXISTS(SELECT 1 FROM client_prices WHERE catalogue_id=?1)",[id],|r|r.get::<_,bool>(0))?){return Err(rusqlite::Error::InvalidQuery);}
    let mut next=rules.to_vec();next.sort_by(|a,b|(a.min,a.max,&a.sides,&a.groups).cmp(&(b.min,b.max,&b.sides,&b.groups)));
    let old=load_rules(&tx,id)?;
    if old==next{return Ok(());}
    // Preserve all already-agreed prices. An unresolved legacy case must be settled
    // explicitly before changing its schedule, never repriced implicitly.
    freeze_unpriced(&tx,&kind,&material,None)?;
    tx.execute("DELETE FROM catalogue_rules WHERE catalogue_id=?1",[id])?;
    for r in &next{tx.execute("INSERT INTO catalogue_rules(catalogue_id,min_teeth,max_teeth,sides,groups,price_minor) VALUES(?1,?2,?3,?4,?5,?6)",params![id,r.min,r.max,r.sides,r.groups,r.price])?;}
    tx.execute("INSERT INTO catalogue_rule_history(catalogue_id,previous_rules,new_rules,actor,reason) VALUES(?1,?2,?3,?4,?5)",params![id,snapshot(&old),snapshot(&next),actor,reason.trim()])?;
    tx.commit()
}

#[derive(Debug,Clone,Copy,Default,PartialEq,Eq)]
pub struct Estimate{pub sale:Option<i64>,pub cost:Option<i64>}
pub fn units(per_element:bool,teeth:&str)->Option<i64>{
    if !per_element{return Some(1);}
    if !super::fdi_valid(teeth){return None;}
    let n=crate::dental_catalogue::selected_teeth(teeth).len() as i64;
    (n>0).then_some(n)
}
pub fn calculate(per_element:bool,teeth:&str,rate:i64,material:Option<i64>,labour:Option<i64>,fixed:Option<i64>,explicit:Option<i64>)->Estimate{
    let n=units(per_element,teeth);
    let sale=explicit.or_else(||n.and_then(|n|rate.checked_mul(n)));
    let cost=n.and_then(|n|material?.checked_add(labour?)?.checked_mul(n)?.checked_add(fixed?));
    Estimate{sale,cost}
}
pub fn estimate(catalogue:&[CatalogueItem],prices:&[ClientPrice],dentist:Option<i64>,kind:&str,material:&str,teeth:&str,explicit:Option<i64>)->Estimate{
    let Some(c)=catalogue.iter().find(|c|c.kind==kind.trim()&&c.material==material.trim()) else{return Estimate{sale:explicit,cost:None};};
    let rate=prices.iter().find(|p|Some(p.dentist_id)==dentist&&p.catalogue_id==c.id).map(|p|p.amount).unwrap_or(c.price_minor);
    let mut e=calculate(c.per_element,teeth,rate,c.material_cost,c.labour_cost,c.fixed_cost,explicit);
    if !c.rules.is_empty(){e.sale=explicit.or_else(||rule_price(&c.rules,teeth));}
    e
}
pub(crate) fn estimate_db(c:&Connection,dentist:i64,kind:&str,material:&str,teeth:&str,explicit:Option<i64>)->SqlResult<Estimate>{
    let rule=c.query_row("SELECT c.id,c.per_element,COALESCE(cp.price_minor,c.price_minor),c.material_cost_minor,c.labour_cost_minor,c.fixed_cost_minor FROM catalogue c LEFT JOIN client_prices cp ON cp.catalogue_id=c.id AND cp.dentist_id=?1 WHERE c.kind=?2 AND c.material=?3",params![dentist,kind.trim(),material.trim()],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,bool>(1)?,r.get::<_,i64>(2)?,r.get::<_,Option<i64>>(3)?,r.get::<_,Option<i64>>(4)?,r.get::<_,Option<i64>>(5)?))).optional()?;
    Ok(match rule{Some((id,per,rate,m,l,f))=>{let mut e=calculate(per,teeth,rate,m,l,f,explicit);let rules=load_rules(c,id)?;if !rules.is_empty(){e.sale=explicit.or_else(||rule_price(&rules,teeth));}e},None=>Estimate{sale:explicit,cost:None}})
}
/// Capture the actual billing rule at the time a price is agreed, not at invoice export.
pub(super) fn agreed_units(c:&Connection,dentist:i64,kind:&str,material:&str,teeth:&str,explicit:Option<i64>)->SqlResult<(Option<i64>,Option<i64>)>{
    if let Some(price)=explicit{return Ok((Some(1),Some(price)));}
    let rule=c.query_row("SELECT c.id,c.per_element,COALESCE(cp.price_minor,c.price_minor) FROM catalogue c LEFT JOIN client_prices cp ON cp.catalogue_id=c.id AND cp.dentist_id=?1 WHERE c.kind=?2 AND c.material=?3",params![dentist,kind.trim(),material.trim()],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,bool>(1)?,r.get::<_,i64>(2)?))).optional()?;
    Ok(match rule{Some((id,per,rate))=>{let rules=load_rules(c,id)?;if !rules.is_empty(){match rule_price(&rules,teeth){Some(v)=>(Some(1),Some(v)),None=>(None,None)}}else{match units(per,teeth){Some(n) if rate.checked_mul(n).is_some()=>(Some(n),Some(rate)),_=>(None,None)}}},None=>(None,None)})
}
#[derive(Debug,Clone)]
pub struct TariffHistory {pub catalogue_id:i64,pub dentist_id:Option<i64>,pub service:String,pub client:Option<String>,pub old_price:Option<i64>,pub new_price:Option<i64>,pub old_unit:Option<bool>,pub new_unit:Option<bool>,pub actor:String,pub reason:String,pub date:String}
pub fn tariff_history(path:&Path)->SqlResult<Vec<TariffHistory>>{
    let c=open(path)?;
    let mut q=c.prepare("SELECT catalogue_id,dentist_id,service,client,old_price,new_price,old_unit,new_unit,actor,reason,datetime(changed_at,'localtime') FROM tariff_history ORDER BY id DESC")?;
    let rows=q.query_map([],|r|Ok(TariffHistory{catalogue_id:r.get(0)?,dentist_id:r.get(1)?,service:r.get(2)?,client:r.get(3)?,old_price:r.get(4)?,new_price:r.get(5)?,old_unit:r.get(6)?,new_unit:r.get(7)?,actor:r.get(8)?,reason:r.get(9)?,date:r.get(10)?}))?;
    rows.collect()
}
pub(super) fn freeze_unpriced(tx:&Connection,kind:&str,material:&str,dentist:Option<i64>)->SqlResult<()>{
    let rows:Vec<(i64,i64,String)> = {
        let mut s=tx.prepare("SELECT p.id,o.dentist_id,p.tooth_numbers FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.kind=?1 AND p.material=?2 AND p.agreed_price_minor IS NULL AND o.cancelled=0 AND (?3 IS NULL OR o.dentist_id=?3) AND NOT EXISTS(SELECT 1 FROM invoice_orders WHERE order_id=o.id)")?;
        let rows=s.query_map(params![kind,material,dentist],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        rows.collect::<SqlResult<Vec<_>>>()?
    };
    for (id,d,teeth) in rows{
        let e=estimate_db(tx,d,kind,material,&teeth,None)?;
        if let Some(price)=e.sale{
            let (quantity,rate)=agreed_units(tx,d,kind,material,&teeth,None)?;
            tx.execute("UPDATE prostheses SET agreed_price_minor=?1,estimated_cost_minor=COALESCE(estimated_cost_minor,?2),agreed_quantity=?3,agreed_unit_price_minor=?4 WHERE id=?5",params![price,e.cost,quantity,rate,id])?;
        }else{return Err(rusqlite::Error::InvalidQuery);}
    }
    Ok(())
}
pub fn save_tariff(path:&Path,id:Option<i64>,kind:&str,material:&str,price:i64,per_element:bool,material_cost:Option<i64>,labour_cost:Option<i64>,fixed_cost:Option<i64>)->SqlResult<()>{
    save_tariff_audited(path,id,kind,material,price,per_element,material_cost,labour_cost,fixed_cost,"","")
}
pub fn save_tariff_audited(path:&Path,id:Option<i64>,kind:&str,material:&str,price:i64,per_element:bool,material_cost:Option<i64>,labour_cost:Option<i64>,fixed_cost:Option<i64>,actor:&str,reason:&str)->SqlResult<()>{
    if kind.trim().is_empty()||material.trim().is_empty()||price<0||[material_cost,labour_cost,fixed_cost].into_iter().flatten().any(|v|v<0){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (id,old,old_unit)=if let Some(id)=id{
        let (k,m,per,old):(String,String,bool,i64)=tx.query_row("SELECT kind,material,per_element,price_minor FROM catalogue WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
        if k!=kind.trim()||m!=material.trim(){return Err(rusqlite::Error::InvalidQuery);}
        if per_element&&!load_rules(&tx,id)?.is_empty(){return Err(rusqlite::Error::InvalidQuery);}
        if per!=per_element&&tx.query_row("SELECT EXISTS(SELECT 1 FROM client_prices WHERE catalogue_id=?1)",[id],|r|r.get::<_,bool>(0))?{return Err(rusqlite::Error::InvalidQuery);}
        freeze_unpriced(&tx,&k,&m,None)?;
        tx.execute("UPDATE catalogue SET price_minor=?1,per_element=?2,material_cost_minor=?3,labour_cost_minor=?4,fixed_cost_minor=?5 WHERE id=?6",params![price,per_element,material_cost,labour_cost,fixed_cost,id])?;
        (id,Some(old),Some(per))
    }else{
        tx.execute("INSERT INTO catalogue(kind,material,price_minor,per_element,material_cost_minor,labour_cost_minor,fixed_cost_minor) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![kind.trim(),material.trim(),price,per_element,material_cost,labour_cost,fixed_cost])?;
        (tx.last_insert_rowid(),None,None)
    };
    if old!=Some(price)||old_unit!=Some(per_element){
        tx.execute("INSERT INTO tariff_history(catalogue_id,service,old_price,new_price,old_unit,new_unit,actor,reason) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![id,format!("{} / {}",kind.trim(),material.trim()),old,price,old_unit,per_element,actor,reason.trim()])?;
    }
    tx.commit()
}
#[cfg(test)]mod tests{use super::*;#[test]fn arithmetic(){
    assert_eq!(calculate(true,"21 22 23",450000,Some(150000),Some(80000),Some(100000),None),Estimate{sale:Some(1350000),cost:Some(790000)});
    assert_eq!(calculate(false,"21 22 23",450000,None,None,None,None).sale,Some(450000));
    assert_eq!(calculate(true,"",450000,None,None,None,None).sale,None);
    assert_eq!(calculate(true,"21 21",450000,None,None,None,None).sale,None);
    assert_eq!(calculate(true,"21 22",i64::MAX,None,None,None,None).sale,None);
    assert_eq!(calculate(true,"21 22",450000,None,None,None,Some(100)).sale,Some(100));
}}

#[cfg(test)]mod graduated_tests{
    use super::*;
    fn r(min:u8,max:u8,sides:&str,groups:&str,price:i64)->TariffRule{TariffRule{min,max,sides:sides.into(),groups:groups.into(),price}}
    #[test]fn graduated_geometry(){
        let rules=vec![r(1,1,"any","any",100),r(2,3,"unilateral","contiguous",200),r(2,3,"unilateral","separate",300),r(2,3,"bilateral","any",400)];
        assert!(rules_valid(&rules));
        assert_eq!(rule_price(&rules,"14 15"),Some(200));
        assert_eq!(rule_price(&rules,"14 16"),Some(300));
        assert_eq!(rule_price(&rules,"11 21"),Some(400));
        assert_eq!(rule_price(&rules,"14 44"),None);
        assert_eq!(rule_price(&rules,"14 15 16 17"),None);
        assert!(!rules_valid(&[r(1,3,"any","any",100),r(2,2,"bilateral","any",200)]));
    }
    #[test]fn persisted_schedule_matches_estimate_and_snapshot(){
        let path=std::env::temp_dir().join(format!("novalab-graduated-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        super::super::initialize(&path).unwrap();
        super::super::add_catalogue(&path,"Partielle test","Flexible test",100).unwrap();
        let id=super::super::load_catalogue(&path).unwrap()[0].id;
        let rules=vec![r(2,3,"unilateral","any",200),r(2,3,"bilateral","any",300)];
        save_rules(&path,id,&rules,"test","configuration").unwrap();
        let cat=super::super::load_catalogue(&path).unwrap();
        let c=open(&path).unwrap();
        for (teeth,amount) in [("14 15",Some(200)),("14 24",Some(300)),("14",None)]{
            assert_eq!(estimate(&cat,&[],None,"Partielle test","Flexible test",teeth,None).sale,amount);
            assert_eq!(estimate_db(&c,1,"Partielle test","Flexible test",teeth,None).unwrap().sale,amount);
            assert_eq!(agreed_units(&c,1,"Partielle test","Flexible test",teeth,None).unwrap().1,amount);
        }
        assert_eq!(estimate_db(&c,1,"Partielle test","Flexible test","14",Some(500)).unwrap().sale,Some(500));
        drop(c);let _=std::fs::remove_file(path);
    }
}

/// Target margin is profit / selling price, expressed in basis points (100 = 1%).
/// Round upward to the chosen price increment, so rounding cannot undercut the target.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct PriceRecommendation{pub cost:i64,pub target_bps:i64,pub price:i64,pub profit:i64}
pub fn recommend_price(cost:i64,target_bps:i64,increment:i64)->Option<PriceRecommendation>{
    if cost<0||!(0..10000).contains(&target_bps)||increment<=0{return None;}
    let denominator=i128::from(10000-target_bps)*i128::from(increment);
    let numerator=i128::from(cost)*10000;
    let price=i64::try_from(((numerator+denominator-1)/denominator)*i128::from(increment)).ok()?;
    Some(PriceRecommendation{cost,target_bps,price,profit:price.checked_sub(cost)?})
}
/// Signed margin on sale. A zero selling price has no defined percentage.
pub fn sale_margin_bps(cost:i64,price:i64)->Option<i64>{
    if cost<0||price<=0{return None;}
    i64::try_from((i128::from(price)-i128::from(cost))*10000/i128::from(price)).ok()
}
#[cfg(test)]mod recommendation_tests{
    use super::*;
    #[test]fn margin_and_rounding(){
        assert_eq!(recommend_price(500000,3500,10000).unwrap().price,770000);
        assert_eq!(recommend_price(500000,0,1).unwrap().price,500000);
        assert_eq!(recommend_price(1,1,1).unwrap().price,2);
        assert_eq!(sale_margin_bps(500000,800000),Some(3750));
        assert_eq!(sale_margin_bps(120,100),Some(-2000));
        assert_eq!(sale_margin_bps(100,0),None);
        assert!(recommend_price(i64::MAX,9999,1).is_none());
        assert!(recommend_price(100,10000,1).is_none());
        assert!(recommend_price(-1,3000,1).is_none());
        assert!(recommend_price(100,3000,0).is_none());
    }
}
