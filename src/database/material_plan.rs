//! Versioned laboratory-defined material recipes. Estimates never mutate stock.
use rusqlite::{params,Connection,OptionalExtension,TransactionBehavior,Result as SqlResult};
use std::path::Path;
use crate::auth::{Account,Role};
pub(super) fn migrate(c:&Connection)->SqlResult<()>{
    c.execute_batch("CREATE TABLE material_plan_revisions(
        id INTEGER PRIMARY KEY,kind TEXT NOT NULL,material TEXT NOT NULL,method TEXT NOT NULL DEFAULT '',
        actor TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT(datetime('now')),
        CHECK(length(trim(kind))>0 AND length(trim(material))>0)
    );
    CREATE INDEX material_plan_lookup ON material_plan_revisions(kind,material,method,id);
    CREATE TABLE material_plan_lines(
        revision_id INTEGER NOT NULL REFERENCES material_plan_revisions(id),
        item_id INTEGER NOT NULL REFERENCES stock_items(id),
        unit TEXT NOT NULL,quantity INTEGER NOT NULL CHECK(quantity>0),
        per_element INTEGER NOT NULL CHECK(per_element IN(0,1)),
        waste_bps INTEGER NOT NULL CHECK(waste_bps BETWEEN 0 AND 10000),
        PRIMARY KEY(revision_id,item_id,per_element)
    );")
}
pub(super) fn migrate_cad_provenance(c:&Connection)->SqlResult<()>{
    c.execute_batch("CREATE TABLE material_recipe_cad_sources(
        revision_id INTEGER NOT NULL,item_id INTEGER NOT NULL,per_element INTEGER NOT NULL,
        mapping_id INTEGER NOT NULL REFERENCES cad_stock_mappings(id),
        PRIMARY KEY(revision_id,item_id,per_element),
        FOREIGN KEY(revision_id,item_id,per_element) REFERENCES material_plan_lines(revision_id,item_id,per_element)
    );
    CREATE TRIGGER recipe_cad_source_guard BEFORE INSERT ON material_recipe_cad_sources BEGIN
        SELECT CASE WHEN NOT EXISTS(SELECT 1 FROM cad_stock_mappings m JOIN stock_items i ON i.id=m.stock_item_id JOIN product_variants v ON v.id=m.variant_id AND v.id=i.variant_id WHERE m.id=NEW.mapping_id AND i.id=NEW.item_id AND v.active=1) THEN RAISE(ABORT,'Correspondance CAO invalide') END;
    END;
    CREATE TRIGGER recipe_cad_source_no_update BEFORE UPDATE ON material_recipe_cad_sources BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
    CREATE TRIGGER recipe_cad_source_no_delete BEFORE DELETE ON material_recipe_cad_sources BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;")
}
pub fn recipe_cad_sources(path:&Path,revision:i64)->SqlResult<std::collections::BTreeMap<(i64,bool),i64>>{
    let c=super::open(path)?;
    let mut q=c.prepare("SELECT item_id,per_element,mapping_id FROM material_recipe_cad_sources WHERE revision_id=?1")?;
    let rows=q.query_map([revision],|r|Ok(((r.get::<_,i64>(0)?,r.get::<_,bool>(1)?),r.get::<_,i64>(2)?)))?;
    rows.collect()
}
#[derive(Debug,Clone)]
pub struct RecipeLine{pub item:i64,pub quantity:i64,pub per_element:bool,pub waste_bps:i64}
#[derive(Debug,Clone)]
pub struct PlannedLine{pub item:i64,pub name:String,pub unit:String,pub quantity:i64,pub available:i64,pub amount:Option<i64>}
#[derive(Debug,Clone)]
pub struct MaterialEstimate{pub revision:i64,pub lines:Vec<PlannedLine>,pub subtotal:i64,pub missing:usize}
impl MaterialEstimate{pub fn complete(&self)->Option<i64>{(self.missing==0).then_some(self.subtotal)}}
fn text_ok(s:&str)->bool{s.chars().count()<=160&&!s.chars().any(char::is_control)}
/// Waste is an additional percentage of net quantity, rounded up to a stock increment.
/// Discrete stock units use whole pieces; mass/volume/length use thousandths.
fn required(quantity:i64,elements:i64,per_element:bool,waste:i64,discrete:bool)->Option<i64>{
    if quantity<=0||elements<=0||!(0..=10000).contains(&waste){return None;}
    let n=i128::from(quantity)*i128::from(if per_element{elements}else{1})*i128::from(10000+waste);
    let step=if discrete{1000i128}else{1};
    let divisor=10000*step;
    i64::try_from(((n+divisor-1)/divisor)*step).ok()
}
fn discrete(unit:&str)->bool{matches!(unit,"pièce"|"carte"|"ensemble"|"disque"|"bloc"|"lingot"|"kit"|"cartouche"|"feuille")}
/// An empty revision explicitly disables a recipe. Previous revisions remain intact.
pub fn save_material_recipe(path:&Path,actor:&Account,kind:&str,material:&str,method:&str,lines:&[RecipeLine])->Result<i64,String>{
    save_material_recipe_reviewed(path,actor,kind,material,method,lines,&[],None,false)
}
/// Explicit editor save preserves reviewed CAD origins and rejects stale recipe edits.
pub fn save_material_recipe_reviewed(path:&Path,actor:&Account,kind:&str,material:&str,method:&str,lines:&[RecipeLine],sources:&[(i64,bool,i64)],expected:Option<i64>,check_revision:bool)->Result<i64,String>{
    let err=|e:rusqlite::Error|e.to_string();
    if sources.len()>lines.len(){return Err("Origines CAO invalides.".into());}
    if kind.trim().is_empty()||material.trim().is_empty()||[kind,material,method].iter().any(|s|!text_ok(s))||lines.len()>100{return Err("Modèle de consommation invalide.".into());}
    let mut c=super::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;
    if actor.role!=Role::Admin||!tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND role='admin' AND session_version=?2)",params![actor.id,actor.session_version],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Accès refusé.".into());}
    if check_revision&&recipe_on(&tx,kind.trim(),material.trim(),method.trim()).map_err(err)?.map(|(id,_)|id)!=expected{return Err("Modèle modifié : rechargez-le avant d’enregistrer.".into());}
    tx.execute("INSERT INTO material_plan_revisions(kind,material,method,actor) VALUES(?1,?2,?3,?4)",params![kind.trim(),material.trim(),method.trim(),actor.username]).map_err(err)?;
    let id=tx.last_insert_rowid();
    for line in lines{
        let (unit,family):(String,Option<String>)=tx.query_row("SELECT i.unit,v.family FROM stock_items i LEFT JOIN product_variants v ON v.id=i.variant_id WHERE i.id=?1",[line.item],|r|Ok((r.get(0)?,r.get(1)?))).map_err(err)?;
        if required(line.quantity,1,line.per_element,line.waste_bps,discrete(&unit)).is_none()||family.as_deref().is_some_and(|f|!super::validate_structured_quantity(f,&unit,line.quantity)){return Err("Quantité, unité ou perte invalide.".into());}
        tx.execute("INSERT INTO material_plan_lines(revision_id,item_id,unit,quantity,per_element,waste_bps) VALUES(?1,?2,?3,?4,?5,?6)",params![id,line.item,unit,line.quantity,line.per_element,line.waste_bps]).map_err(err)?;
    }
    for &(item,per_element,mapping) in sources{
        if !lines.iter().any(|l|l.item==item&&l.per_element==per_element)||!super::product_identity::cad_recipe_candidate_valid_on(&tx,mapping,item)?{return Err("Correspondance CAO modifiée : révisez la matière.".into());}
        tx.execute("INSERT INTO material_recipe_cad_sources(revision_id,item_id,per_element,mapping_id) VALUES(?1,?2,?3,?4)",params![id,item,per_element,mapping]).map_err(err)?;
    }
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Modèle de consommation enregistré',?2)",params![actor.username,id.to_string()]).map_err(err)?;
    tx.commit().map_err(err)?;Ok(id)
}
pub fn material_recipe(path:&Path,kind:&str,material:&str,method:&str)->SqlResult<Option<(i64,Vec<RecipeLine>)>>{
    recipe_on(&super::open(path)?,kind,material,method)
}
fn recipe_on(c:&Connection,kind:&str,material:&str,method:&str)->SqlResult<Option<(i64,Vec<RecipeLine>)>>{
    let id:Option<i64>=c.query_row("SELECT id FROM material_plan_revisions WHERE kind=?1 AND material=?2 AND method=?3 ORDER BY id DESC LIMIT 1",params![kind,material,method],|r|r.get(0)).optional()?;
    let Some(id)=id else{return Ok(None);};
    let mut q=c.prepare("SELECT item_id,quantity,per_element,waste_bps FROM material_plan_lines WHERE revision_id=?1 ORDER BY item_id,per_element")?;
    let lines=q.query_map([id],|r|Ok(RecipeLine{item:r.get(0)?,quantity:r.get(1)?,per_element:r.get(2)?,waste_bps:r.get(3)?}))?.collect::<SqlResult<Vec<_>>>()?;
    Ok(Some((id,lines)))
}
/// Preview prices the required quantity against eligible physical lots in expiry order.
/// Multiple lines for the same item are combined before allocating stock.
pub fn material_estimate(path:&Path,kind:&str,material:&str,method:&str,elements:i64)->Result<Option<MaterialEstimate>,String>{
    let err=|e:rusqlite::Error|e.to_string();
    if elements<=0||elements>32{return Err("Nombre d’éléments invalide.".into());}
    let mut c=super::open(path).map_err(err)?;
    let tx=c.transaction().map_err(err)?;
    material_estimate_on(&tx,kind,material,method,elements)
}
pub(super) fn material_estimate_on(tx:&Connection,kind:&str,material:&str,method:&str,elements:i64)->Result<Option<MaterialEstimate>,String>{
    let err=|e:rusqlite::Error|e.to_string();
    let Some((revision,lines))=recipe_on(tx,kind,material,method).map_err(err)? else{return Ok(None);};
    if lines.is_empty(){return Ok(None);}
    let mut q=tx.prepare("SELECT item_id,mapping_id FROM material_recipe_cad_sources WHERE revision_id=?1").map_err(err)?;
    for row in q.query_map([revision],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?))).map_err(err)?{let (item,mapping)=row.map_err(err)?;if !super::product_identity::cad_recipe_candidate_valid_on(tx,mapping,item)?{return Err("Correspondance CAO devenue indisponible : révisez le modèle.".into());}}
    for line in &lines{
        let same:bool=tx.query_row("SELECT i.unit=r.unit FROM stock_items i JOIN material_plan_lines r ON r.item_id=i.id WHERE r.revision_id=?1 AND r.item_id=?2 AND r.per_element=?3",params![revision,line.item,line.per_element],|r|r.get(0)).map_err(err)?;
        if !same{return Err("Unité de stock modifiée : révisez le modèle.".into());}
    }
    estimate_lines(&tx,revision,&lines,elements).map(Some)
}
/// Read-only preview of an unsaved draft, using the same calculation as saved recipes.
pub fn preview_material_recipe(path:&Path,lines:&[RecipeLine],elements:i64)->Result<MaterialEstimate,String>{
    let mut c=super::open(path).map_err(|e|e.to_string())?;
    let tx=c.transaction().map_err(|e|e.to_string())?;
    estimate_draft_on(&tx,lines,elements)
}
pub(super) fn estimate_draft_on(c:&Connection,lines:&[RecipeLine],elements:i64)->Result<MaterialEstimate,String>{
    estimate_lines(c,0,lines,elements)
}
fn estimate_lines(tx:&Connection,revision:i64,lines:&[RecipeLine],elements:i64)->Result<MaterialEstimate,String>{
    let err=|e:rusqlite::Error|e.to_string();
    if elements<=0||elements>32||lines.is_empty()||lines.len()>100{return Err("Simulation hors limites.".into());}
    let mut seen=std::collections::BTreeSet::new();
    let mut quantities=std::collections::BTreeMap::<i64,(String,String,i64)>::new();
    for line in lines{
        if !seen.insert((line.item,line.per_element)){return Err("Matière en double pour le même mode de calcul.".into());}
        let (name,unit,family):(String,String,Option<String>)=tx.query_row("SELECT i.name,i.unit,v.family FROM stock_items i LEFT JOIN product_variants v ON v.id=i.variant_id WHERE i.id=?1",[line.item],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(err)?;
        if family.as_deref().is_some_and(|f|!super::validate_structured_quantity(f,&unit,line.quantity)){return Err("Quantité incompatible avec l’unité.".into());}
        let q=required(line.quantity,elements,line.per_element,line.waste_bps,discrete(&unit)).ok_or("Quantité hors limites.")?;
        let entry=quantities.entry(line.item).or_insert((name,unit,0));entry.2=entry.2.checked_add(q).ok_or("Quantité hors limites.")?;
    }
    let mut estimate=MaterialEstimate{revision,lines:Vec::new(),subtotal:0,missing:0};
    for (item,(name,unit,quantity)) in quantities{
        let mut stmt=tx.prepare("SELECT balance,unit_cost_minor FROM stock_lots WHERE item_id=?1 AND balance>0 AND (expiry='' OR expiry>=date('now','localtime')) ORDER BY expiry='',expiry,id").map_err(err)?;
        let rows=stmt.query_map([item],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,Option<i64>>(1)?))).map_err(err)?;
        let mut left=quantity;let mut available=0i64;let mut sum=0i64;let mut known=true;
        for row in rows{
            let (balance,rate)=row.map_err(err)?;available=available.checked_add(balance).ok_or("Stock hors limites.")?;
            let take=left.min(balance);if take==0{continue;}left-=take;
            if let Some(rate)=rate{sum=sum.checked_add(super::proportional_cost(rate,take,1000).ok_or("Coût hors limites.")?).ok_or("Coût hors limites.")?;}else{known=false;}
        }
        let amount=(known&&left==0).then_some(sum);
        if let Some(n)=amount{estimate.subtotal=estimate.subtotal.checked_add(n).ok_or("Coût hors limites.")?;}else{estimate.missing+=1;}
        estimate.lines.push(PlannedLine{item,name,unit,quantity,available,amount});
    }
    Ok(estimate)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn rounding_and_waste(){assert_eq!(required(250,3,true,1000,false),Some(825));assert_eq!(required(1000,2,true,1000,true),Some(3000));assert_eq!(required(500,3,false,0,false),Some(500));assert_eq!(required(i64::MAX,32,true,10000,false),None);}
    #[test]fn reviewed_cad_recipe_origin_and_stale_save(){
        let path=std::env::temp_dir().join(format!("novalab-cad-recipe-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        super::super::initialize(&path).unwrap();crate::auth::create(&path,None,"admin","Test-only-password-123",Role::Admin).unwrap();
        let actor=crate::auth::login(&path,"admin","Test-only-password-123").unwrap();
        let draft=super::super::ProductDraft{family:"gypsum",name:"Fixture gypsum",manufacturer:"Fixture",brand:"",line:"",reference:"M1",attributes:&[]};
        let item=super::super::create_structured_stock(&path,&actor,&draft,"g",0,None).unwrap();
        let xml=br#"<WorkParameterDB><Name>Test</Name><Materials><MaterialProperties/><MaterialList><Material><ShortName>M1</ShortName></Material></MaterialList></Materials><WorkTypes><NumericParameters/><TextualParameters/><WorkTypeList><WorkType><ShortName>W1</ShortName><MaterialList><Material Id="M1"/></MaterialList></WorkType></WorkTypeList></WorkTypes></WorkParameterDB>"#;
        super::super::save_cad_stock_mapping(&path,&actor,xml,"W1","M1",item,"Fixture reviewed").unwrap();
        let candidates=super::super::cad_recipe_candidates(&path,&actor,"M1").unwrap();
        let mapping=candidates[0].mapping_id;
        let lines=[RecipeLine{item,quantity:1000,per_element:false,waste_bps:0}];
        let sources=[(item,false,mapping)];
        let revision=save_material_recipe_reviewed(&path,&actor,"Couronne","Fixture","",&lines,&sources,None,true).unwrap();
        assert_eq!(recipe_cad_sources(&path,revision).unwrap().get(&(item,false)),Some(&mapping));
        assert!(save_material_recipe_reviewed(&path,&actor,"Couronne","Fixture","",&lines,&sources,None,true).is_err());
        let next=save_material_recipe_reviewed(&path,&actor,"Couronne","Fixture","",&lines,&sources,Some(revision),true).unwrap();
        assert_ne!(revision,next);assert_eq!(recipe_cad_sources(&path,next).unwrap().get(&(item,false)),Some(&mapping));
        let c=super::super::open(&path).unwrap();c.execute("UPDATE product_variants SET active=0",[]).unwrap();drop(c);
        assert!(material_estimate(&path,"Couronne","Fixture","",1).is_err());
        assert!(save_material_recipe_reviewed(&path,&actor,"Couronne","Fixture","",&lines,&sources,Some(next),true).is_err());
        std::fs::remove_file(path).unwrap();
    }
    #[test]fn estimate_does_not_change_stock(){
        let path=std::env::temp_dir().join(format!("novalab-recipe-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        super::super::initialize(&path).unwrap();crate::auth::create(&path,None,"admin","Test-only-password-123",Role::Admin).unwrap();
        let actor=crate::auth::login(&path,"admin","Test-only-password-123").unwrap();
        super::super::add_stock_item(&path,"Test gypsum","g",0).unwrap();
        let item=super::super::stock_items(&path).unwrap()[0].id;
        super::super::add_stock_lot(&path,item,"LOT","").unwrap();let lot=super::super::stock_lots(&path,item).unwrap()[0].id;
        super::super::move_stock(&path,lot,10000,"Test",None).unwrap();
        super::super::set_lot_cost(&path,lot,100,"admin").unwrap();
        let lines=[RecipeLine{item,quantity:2000,per_element:true,waste_bps:0},RecipeLine{item,quantity:1000,per_element:false,waste_bps:0}];
        let preview=preview_material_recipe(&path,&lines,2).unwrap();assert_eq!(preview.complete(),Some(500));assert_eq!(preview.revision,0);
        assert!(material_recipe(&path,"Couronne","Test","").unwrap().is_none());
        save_material_recipe(&path,&actor,"Couronne","Test","",&lines).unwrap();
        let est=material_estimate(&path,"Couronne","Test","",2).unwrap().unwrap();assert_eq!(est.complete(),Some(500));assert_eq!(est.lines[0].quantity,5000);
        assert_eq!(super::super::stock_lots(&path,item).unwrap()[0].balance,10000);
        assert_eq!(material_estimate(&path,"Couronne","Test","",6).unwrap().unwrap().complete(),None);
        save_material_recipe(&path,&actor,"Couronne","Test","",&[]).unwrap();assert!(material_estimate(&path,"Couronne","Test","",2).unwrap().is_none());
        std::fs::remove_file(path).unwrap();
    }
}

pub(super) fn migrate_snapshots(c:&Connection)->SqlResult<()>{
    c.execute_batch("CREATE TABLE prescription_material_plans(
        id INTEGER PRIMARY KEY,prosthesis_id INTEGER NOT NULL REFERENCES prostheses(id) ON DELETE CASCADE,
        recipe_revision INTEGER REFERENCES material_plan_revisions(id),
        kind TEXT NOT NULL,material TEXT NOT NULL,method TEXT NOT NULL,teeth TEXT NOT NULL,
        status TEXT NOT NULL CHECK(status IN ('estimated','incomplete','no_recipe','unavailable')),
        subtotal_minor INTEGER CHECK(subtotal_minor>=0), missing INTEGER NOT NULL DEFAULT 0 CHECK(missing>=0),
        created_at TEXT NOT NULL DEFAULT(datetime('now'))
    );
    CREATE INDEX prescription_material_plan_lookup ON prescription_material_plans(prosthesis_id,id);
    CREATE TABLE prescription_material_lines(
        plan_id INTEGER NOT NULL REFERENCES prescription_material_plans(id) ON DELETE CASCADE,
        item_id INTEGER NOT NULL REFERENCES stock_items(id),name TEXT NOT NULL,unit TEXT NOT NULL,
        quantity INTEGER NOT NULL CHECK(quantity>0),available INTEGER NOT NULL CHECK(available>=0),
        amount_minor INTEGER CHECK(amount_minor>=0),PRIMARY KEY(plan_id,item_id)
    );")
}
#[derive(Debug,Clone)]
pub struct PrescriptionMaterialPlan{
    pub id:i64,pub revision:Option<i64>,pub status:String,pub subtotal:Option<i64>,pub missing:i64,pub created_at:String,pub lines:Vec<PlannedLine>,
}
/// Called inside the same transaction as the prescription insert or material-relevant edit.
/// No fallback to a different manufacturing method, no automatic price override.
pub(super) fn snapshot_material_plan(tx:&Connection,id:i64,kind:&str,material:&str,method:&str,teeth:&str)->SqlResult<()>{
    let elements=crate::dental_catalogue::selected_teeth(teeth).len() as i64;
    let (kind,material,method)=(kind.trim(),material.trim(),method.trim());
    // Distinguish a missing/disabled recipe from an unusable estimate.
    let recipe=recipe_on(tx,kind,material,method)?;
    let revision=recipe.as_ref().map(|(id,_)|*id);
    let result=material_estimate_on(tx,kind,material,method,elements);
    let (status,subtotal,missing)=match &result{
        Ok(Some(e))=>(if e.missing==0{"estimated"}else{"incomplete"},Some(e.subtotal),e.missing as i64),
        Ok(None)=>("no_recipe",None,0),
        Err(_)=>("unavailable",None,0),
    };
    tx.execute("INSERT INTO prescription_material_plans(prosthesis_id,recipe_revision,kind,material,method,teeth,status,subtotal_minor,missing) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![id,revision,kind,material,method,teeth.trim(),status,subtotal,missing])?;
    let plan=tx.last_insert_rowid();
    if let Ok(Some(e))=result{
        for line in e.lines{
            tx.execute("INSERT INTO prescription_material_lines(plan_id,item_id,name,unit,quantity,available,amount_minor) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![plan,line.item,line.name,line.unit,line.quantity,line.available,line.amount])?;
        }
    }
    Ok(())
}
pub(super) fn prescription_material_plan_on(c:&Connection,prosthesis:i64)->SqlResult<Option<PrescriptionMaterialPlan>>{
    let plan=c.query_row("SELECT id,recipe_revision,status,subtotal_minor,missing,datetime(created_at,'localtime') FROM prescription_material_plans WHERE prosthesis_id=?1 ORDER BY id DESC LIMIT 1",[prosthesis],|r|Ok(PrescriptionMaterialPlan{id:r.get(0)?,revision:r.get(1)?,status:r.get(2)?,subtotal:r.get(3)?,missing:r.get(4)?,created_at:r.get(5)?,lines:vec![]})).optional()?;
    let Some(mut plan)=plan else{return Ok(None);};
    let mut q=c.prepare("SELECT item_id,name,unit,quantity,available,amount_minor FROM prescription_material_lines WHERE plan_id=?1 ORDER BY item_id")?;
    plan.lines=q.query_map([plan.id],|r|Ok(PlannedLine{item:r.get(0)?,name:r.get(1)?,unit:r.get(2)?,quantity:r.get(3)?,available:r.get(4)?,amount:r.get(5)?}))?.collect::<SqlResult<Vec<_>>>()?;
    Ok(Some(plan))
}
#[cfg(test)]mod snapshot_tests{
    use super::*;
    #[test]fn snapshots_are_independent_of_later_prices(){
        let path=std::env::temp_dir().join(format!("novalab-plan-snapshot-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        super::super::initialize(&path).unwrap();
        crate::auth::create(&path,None,"admin","Test-only-password-123",Role::Admin).unwrap();
        let actor=crate::auth::login(&path,"admin","Test-only-password-123").unwrap();
        super::super::add_stock_item(&path,"Test plaster","g",0).unwrap();
        let item=super::super::stock_items(&path).unwrap()[0].id;
        super::super::add_stock_lot(&path,item,"LOT","").unwrap();let lot=super::super::stock_lots(&path,item).unwrap()[0].id;
        super::super::move_stock(&path,lot,10000,"Test",None).unwrap();
        super::super::set_lot_cost(&path,lot,100,"admin").unwrap();
        save_material_recipe(&path,&actor,"Couronne","Test","",&[RecipeLine{item,quantity:2000,per_element:true,waste_bps:0}]).unwrap();
        {
            let mut c=super::super::open(&path).unwrap();let tx=c.transaction().unwrap();
            tx.execute("INSERT INTO dentists(id,name) VALUES(900,'Test')",[]).unwrap();
            tx.execute("INSERT INTO orders(id,reference,dentist_id,received_on) VALUES(900,'PLAN-TEST',900,'2026-01-01')",[]).unwrap();
            tx.execute("INSERT INTO prostheses(id,order_id,kind,material,tooth_numbers) VALUES(900,900,'Couronne','Test','11')",[]).unwrap();
            snapshot_material_plan(&tx,900,"Couronne","Test","","11").unwrap();tx.commit().unwrap();
            assert_eq!(prescription_material_plan_on(&c,900).unwrap().unwrap().subtotal,Some(200));
        }
        super::super::set_lot_cost(&path,lot,300,"admin").unwrap();
        {let c=super::super::open(&path).unwrap();assert_eq!(prescription_material_plan_on(&c,900).unwrap().unwrap().subtotal,Some(200));}
        assert_eq!(super::super::stock_lots(&path,item).unwrap()[0].balance,10000);
        std::fs::remove_file(path).unwrap();
    }
}
