use rusqlite::{params,OptionalExtension,Result as SqlResult};
use std::path::Path;
use super::open;

#[derive(Debug, Clone)]
pub struct Order {
    pub id: i64,
    pub reference: String,
    pub dentist: String,
    pub dentist_id:i64,pub patient_id:Option<i64>,pub received:String,pub notes:String,pub patient_ref:String,
    pub due: String,
    pub status: String,
    pub overdue: bool,
    pub today: bool,
    pub total: i64,
    pub delivered: i64,
}

#[derive(Debug, Clone)]
pub struct Prosthesis {
    pub id: i64,
    pub kind: String,
    pub material: String,
    pub teeth: String,
    pub shade: String,
    pub technician: String,
    pub stage: String,
    pub batch: String,
    pub personnel_id: Option<i64>,
    pub details:crate::dental_catalogue::Details,
    pub workflow:Vec<String>,pub agreed_price:Option<i64>,pub estimated_cost:Option<i64>,
}

pub const STAGES: [&str; 7] = ["reception", "preparation", "fabrication", "essayage", "finition", "prete", "livree"];
pub fn stage_label(stage: &str) -> &str {
    match stage {
        "reception" => "Réception", "preparation" => "Préparation",
        "fabrication" => "Fabrication", "essayage" => "Essayage",
        "finition" => "Finition / contrôle", "prete" => "Prête à livrer",
        "livree" => "Livrée", _ => super::OPTIONAL.iter().find(|(code,_)|*code==stage).map(|(_,label)|*label).unwrap_or("Inconnu"),
    }
}

pub fn add_order(path: &Path, reference: &str, dentist_id: i64, due: &str, notes: &str) -> SqlResult<()> {
    if !crate::barcode::label_reference_valid(reference){return Err(rusqlite::Error::InvalidQuery);}
    let c = open(path)?;
    c.execute("INSERT INTO orders(reference,dentist_id,received_on,due_on,notes) VALUES(?1,?2,date('now','localtime'),NULLIF(?3,''),?4)", params![reference.trim(),dentist_id,due.trim(),notes.trim()])?;
    Ok(())
}

pub fn order_reference(path:&Path,id:i64)->SqlResult<String>{open(path)?.query_row("SELECT reference FROM orders WHERE id=?1",[id],|r|r.get(0))}
pub fn order_id_by_reference(path:&Path,reference:&str)->SqlResult<i64>{open(path)?.query_row("SELECT id FROM orders WHERE reference=?1",[reference.trim()],|r|r.get(0))}

pub fn load_orders(path: &Path) -> SqlResult<Vec<Order>> {
    let c = open(path)?;
    let mut s = c.prepare("SELECT o.id,o.reference,d.name,COALESCE(o.due_on,''), CASE WHEN o.cancelled=1 THEN 'cancelled' WHEN COUNT(p.id)=0 THEN 'empty' WHEN SUM(p.stage='livree')=COUNT(p.id) THEN 'delivered' WHEN SUM(p.stage IN ('prete','livree'))=COUNT(p.id) THEN 'ready' ELSE 'active' END, o.cancelled=0 AND COALESCE(o.due_on<date('now','localtime'),0) AND (COUNT(p.id)=0 OR SUM(p.stage='livree')<COUNT(p.id)), o.cancelled=0 AND COALESCE(o.due_on=date('now','localtime'),0) AND (COUNT(p.id)=0 OR SUM(p.stage='livree')<COUNT(p.id)), COUNT(p.id), COALESCE(SUM(p.stage='livree'),0),o.dentist_id,o.received_on,o.notes,o.patient_ref,o.patient_id FROM orders o JOIN dentists d ON d.id=o.dentist_id LEFT JOIN prostheses p ON p.order_id=o.id GROUP BY o.id ORDER BY o.due_on IS NULL,o.due_on,o.id DESC")?;
    let rows = s.query_map([], |r| Ok(Order{id:r.get(0)?,reference:r.get(1)?,dentist:r.get(2)?,due:r.get(3)?,status:r.get(4)?,overdue:r.get(5)?,today:r.get(6)?,total:r.get(7)?,delivered:r.get(8)?,dentist_id:r.get(9)?,received:r.get(10)?,notes:r.get(11)?,patient_ref:r.get(12)?,patient_id:r.get(13)?}))?;
    let result = rows.collect();
    result
}

#[derive(Debug,Clone)]
pub struct RegistryProsthesis{
    pub id:i64,pub kind:String,pub material:String,pub teeth:String,pub stage:String,pub workflow:Vec<String>,pub personnel_id:Option<i64>,
}
pub fn registry_prostheses(path:&Path)->SqlResult<std::collections::BTreeMap<i64,Vec<RegistryProsthesis>>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT p.order_id,p.id,p.kind,p.material,p.tooth_numbers,p.stage,w.steps,p.personnel_id FROM prostheses p LEFT JOIN prosthesis_workflows w ON w.prosthesis_id=p.id ORDER BY p.order_id,p.id")?;
    let mut rows=s.query([])?;
    let mut result=std::collections::BTreeMap::<i64,Vec<RegistryProsthesis>>::new();
    while let Some(r)=rows.next()?{
        let workflow=super::workflow::decode_steps(r.get(6)?)?;
        result.entry(r.get(0)?).or_default().push(RegistryProsthesis{id:r.get(1)?,kind:r.get(2)?,material:r.get(3)?,teeth:r.get(4)?,stage:r.get(5)?,workflow,personnel_id:r.get(7)?});
    }
    Ok(result)
}
pub fn add_prosthesis(path: &Path, order_id: i64, kind: &str, material: &str, teeth: &str, shade: &str, technician: &str) -> SqlResult<()> {
    add_prescription(path,order_id,kind,material,teeth,shade,technician,&crate::dental_catalogue::Details::default())
}
pub fn add_prescription(path:&Path,order_id:i64,kind:&str,material:&str,teeth:&str,shade:&str,technician:&str,details:&crate::dental_catalogue::Details)->SqlResult<()>{
    let mut c = open(path)?;
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    insert_prescription(&tx,order_id,kind,material,teeth,shade,technician,details)?;
    tx.commit()
}
pub fn add_assigned_prescription(path:&Path,order_id:i64,item:&PrescriptionDraft)->SqlResult<()>{
    if !item.valid(){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let open:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE id=?1 AND cancelled=0 AND NOT EXISTS(SELECT 1 FROM prostheses WHERE order_id=?1 AND stage='livree') AND NOT EXISTS(SELECT 1 FROM invoice_orders WHERE order_id=?1))",[order_id],|r|r.get(0))?;
    if !open{return Err(rusqlite::Error::InvalidQuery);}
    insert_prescription(&tx,order_id,&item.kind,&item.material,&item.teeth,&item.shade,&item.technician,&item.details)?;
    let id:i64=tx.query_row("SELECT MAX(id) FROM prostheses WHERE order_id=?1",[order_id],|r|r.get(0))?;
    super::personnel::assign_new(&tx,id,item.personnel_id)?;
    if let Some(price)=item.agreed_price{tx.execute("UPDATE prostheses SET agreed_price_minor=?1,agreed_quantity=1,agreed_unit_price_minor=?1 WHERE id=?2",params![price,id])?;}
    tx.commit()
}
fn insert_prescription(tx:&rusqlite::Transaction<'_>,order_id:i64,kind:&str,material:&str,teeth:&str,shade:&str,technician:&str,details:&crate::dental_catalogue::Details)->SqlResult<()>{
    if !details.valid(shade)||!details.units_valid(teeth)||kind.trim().is_empty()||!fdi_valid(teeth){return Err(rusqlite::Error::InvalidQuery);}
    // Each restoration has its own identity and workflow within the order.
    let invoiced:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM invoice_orders WHERE order_id=?1)",[order_id],|r|r.get(0))?;
    if invoiced{return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("INSERT INTO prostheses(order_id,kind,material,tooth_numbers,shade,technician,shade_system,material_brand,manufacturer,translucency,manufacturing_method,instructions,product_line,product_series,material_structure) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",params![order_id,kind.trim(),material.trim(),teeth.trim(),shade.trim(),technician.trim(),details.shade_system.trim(),details.brand.trim(),details.manufacturer.trim(),details.translucency.trim(),details.method.trim(),details.instructions.trim(),details.line.trim(),details.series.trim(),details.structure.trim()])?;
    let id = tx.last_insert_rowid();
    let dentist:i64=tx.query_row("SELECT dentist_id FROM orders WHERE id=?1",[order_id],|r|r.get(0))?;
    let e=super::pricing::estimate_db(tx,dentist,kind,material,teeth,None)?;
    let (quantity,rate)=super::pricing::agreed_units(tx,dentist,kind,material,teeth,None)?;
    tx.execute("UPDATE prostheses SET agreed_price_minor=?1,estimated_cost_minor=?2,agreed_quantity=?3,agreed_unit_price_minor=?4 WHERE id=?5",params![e.sale,e.cost,quantity,rate,id])?;
    super::snapshot(tx,id,kind.trim())?;
    save_units(tx,id,details)?;
    super::material_plan::snapshot_material_plan(tx,id,kind,material,&details.method,teeth)?;
    super::production_plan::snapshot_production_estimate(tx,id,kind,material,&details.method,teeth)?;
    tx.execute("INSERT INTO stage_history(prosthesis_id,new_stage) VALUES(?1,'reception')",[id])?;
    Ok(())
}
#[derive(Debug,Clone,Default,serde::Serialize,serde::Deserialize)]
pub struct PrescriptionDraft {
    pub kind:String,pub material:String,pub teeth:String,pub shade:String,pub technician:String,
    pub details:crate::dental_catalogue::Details,pub agreed_price:Option<i64>,pub personnel_id:Option<i64>,
}
impl PrescriptionDraft {
    pub fn valid(&self)->bool{self.agreed_price.is_none_or(|p|p>=0)&&!self.kind.trim().is_empty()&&!self.material.trim().is_empty()&&fdi_valid(&self.teeth)&&self.details.valid(&self.shade)&&self.details.units_valid(&self.teeth)}
}
pub fn create_order_with_prescriptions(path:&Path,reference:&str,dentist:i64,due:&str,notes:&str,items:&[PrescriptionDraft])->SqlResult<i64>{
    let received=crate::order_tools::today(path).ok().and_then(|d|crate::order_tools::iso_date(&d)).ok_or(rusqlite::Error::InvalidQuery)?;
    if items.is_empty(){return Err(rusqlite::Error::InvalidQuery);}
    register_order(path,reference,dentist,&received,due,"",notes,items)
}
pub fn register_order(path:&Path,reference:&str,dentist:i64,received:&str,due:&str,patient:&str,notes:&str,items:&[PrescriptionDraft])->SqlResult<i64>{
    register_order_with_patient(path,reference,dentist,received,due,patient,None,None,notes,items,"")
}
pub fn register_order_with_patient(path:&Path,reference:&str,dentist:i64,received:&str,due:&str,patient_ref:&str,patient_id:Option<i64>,new_patient_name:Option<&str>,notes:&str,items:&[PrescriptionDraft],actor:&str)->SqlResult<i64>{
    if !crate::barcode::label_reference_valid(reference)||!crate::date_valid(received)||(!due.is_empty()&&(!crate::date_valid(due)||due<received))||patient_ref.chars().count()>120||patient_ref.chars().any(char::is_control)||items.is_empty()||!items.iter().all(PrescriptionDraft::valid)||patient_id.is_some()&&new_patient_name.is_some(){return Err(rusqlite::Error::InvalidQuery);}
    let new_patient_name=new_patient_name.map(str::trim);
    if new_patient_name.is_some_and(|name|name.is_empty()||name.chars().count()>200||name.chars().any(char::is_control)){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let selected_patient=match (patient_id,new_patient_name){
        (Some(id),None)=>{
            let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM patients WHERE id=?1)",[id],|r|r.get(0))?;
            if !exists{return Err(rusqlite::Error::QueryReturnedNoRows);}Some(id)
        }
        (None,Some(name))=>{
            tx.execute("INSERT INTO patients(name) VALUES(?1)",[name])?;
            let id=tx.last_insert_rowid();
            if !actor.trim().is_empty(){tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Patient créé',?2)",params![actor.trim(),id.to_string()])?;}
            Some(id)
        }
        (None,None)=>None,
        (Some(_),Some(_))=>return Err(rusqlite::Error::InvalidQuery),
    };
    let patient_reference=patient_ref.trim();
    if let Some(selected)=selected_patient.filter(|_|!patient_reference.is_empty()){
        let alias:Option<i64>=tx.query_row("SELECT patient_id FROM patient_aliases WHERE dentist_id=?1 AND reference=?2",params![dentist,patient_reference],|r|r.get(0)).optional()?;
        match alias{
            Some(existing) if existing!=selected=>return Err(rusqlite::Error::InvalidQuery),
            Some(_)=>{},
            None=>{tx.execute("INSERT INTO patient_aliases(patient_id,dentist_id,reference,source) VALUES(?1,?2,?3,'manual')",params![selected,dentist,patient_reference])?;}
        }
    }
    let resolved_patient=selected_patient;
    tx.execute("INSERT INTO orders(reference,dentist_id,received_on,due_on,notes,patient_ref,patient_id) VALUES(?1,?2,?3,NULLIF(?4,''),?5,?6,?7)",params![reference.trim(),dentist,received,due,notes.trim(),patient_reference,resolved_patient])?;
    let id=tx.last_insert_rowid();
    if resolved_patient.is_none()&&!patient_reference.is_empty(){
        tx.execute("UPDATE orders SET patient_id=(SELECT patient_id FROM patient_aliases WHERE dentist_id=?1 AND reference=?2) WHERE id=?3",params![dentist,patient_reference,id])?;
    }
    for item in items{
        insert_prescription(&tx,id,&item.kind,&item.material,&item.teeth,&item.shade,&item.technician,&item.details)?;
        // Use the inserted prosthesis ID, not a subsequent history row ID.
        let prosthesis_id:i64=tx.query_row("SELECT MAX(id) FROM prostheses WHERE order_id=?1",[id],|r|r.get(0))?;
        super::personnel::assign_new(&tx,prosthesis_id,item.personnel_id)?;
        if let Some(price)=item.agreed_price{
            tx.execute("UPDATE prostheses SET agreed_price_minor=?1,agreed_quantity=1,agreed_unit_price_minor=?1 WHERE id=?2",params![price,prosthesis_id])?;
        }
    }
    tx.commit()?;Ok(id)
}
pub fn create_order_with_prescription(path:&Path,reference:&str,dentist:i64,due:&str,notes:&str,kind:&str,material:&str,teeth:&str,shade:&str,technician:&str,details:&crate::dental_catalogue::Details)->SqlResult<i64>{
    if !crate::barcode::label_reference_valid(reference){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute("INSERT INTO orders(reference,dentist_id,received_on,due_on,notes) VALUES(?1,?2,date('now','localtime'),NULLIF(?3,''),?4)",params![reference.trim(),dentist,due,notes.trim()])?;
    let id=tx.last_insert_rowid();insert_prescription(&tx,id,kind,material,teeth,shade,technician,details)?;tx.commit()?;Ok(id)
}
pub fn edit_prescription(path:&Path,order:i64,id:i64,kind:&str,material:&str,teeth:&str,shade:&str,details:&crate::dental_catalogue::Details,actor:&str)->SqlResult<()>{
    edit_priced_prescription(path,order,id,kind,material,teeth,shade,details,actor,None)
}
/// Financial reconfirmation is an explicit lump sum approved by an administrator.
pub fn edit_priced_prescription(path:&Path,order:i64,id:i64,kind:&str,material:&str,teeth:&str,shade:&str,details:&crate::dental_catalogue::Details,actor:&str,confirmed_price:Option<i64>)->SqlResult<()>{
    if kind.trim().is_empty()||!fdi_valid(teeth)||!details.valid(shade)||!details.units_valid(teeth){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (old_kind,old_material,old_teeth,old_price,dentist):(String,String,String,Option<i64>,i64)=tx.query_row("SELECT p.kind,p.material,p.tooth_numbers,p.agreed_price_minor,o.dentist_id FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=?1 AND o.id=?2",params![id,order],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
    let old_method:String=tx.query_row("SELECT manufacturing_method FROM prostheses WHERE id=?1",[id],|r|r.get(0))?;
    let changed=old_kind!=kind.trim()||old_material!=material.trim()||crate::dental_catalogue::selected_teeth(&old_teeth)!=crate::dental_catalogue::selected_teeth(teeth);
    let plan_changed=changed||old_method!=details.method.trim();
    if changed&&confirmed_price.is_none()||confirmed_price.is_some_and(|p|p<0)||!changed&&confirmed_price.is_some(){return Err(rusqlite::Error::InvalidQuery);}
    // The existing workflow snapshot belongs to the original restoration type.
    // Rebuild it only while still in reception and before any production steps.
    if tx.execute("UPDATE prostheses SET kind=?1,material=?2,tooth_numbers=?3,shade=?4,shade_system=?5,material_brand=?6,manufacturer=?7,translucency=?8,manufacturing_method=?9,instructions=?10,product_line=?13,product_series=?14,material_structure=?15 WHERE id=?11 AND order_id=?12 AND stage='reception' AND batch='' AND NOT EXISTS(SELECT 1 FROM invoice_orders WHERE order_id=?12) AND NOT EXISTS(SELECT 1 FROM stock_movements WHERE prosthesis_id=?11)",params![kind.trim(),material.trim(),teeth.trim(),shade.trim(),details.shade_system,details.brand,details.manufacturer,details.translucency,details.method,details.instructions,id,order,details.line.trim(),details.series.trim(),details.structure.trim()])?!=1{return Err(rusqlite::Error::InvalidQuery);}
    if let Some(price)=confirmed_price{
        let estimate=super::pricing::estimate_db(&tx,dentist,kind,material,teeth,Some(price))?;
        tx.execute("UPDATE prostheses SET agreed_price_minor=?1,agreed_quantity=1,agreed_unit_price_minor=?1,estimated_cost_minor=?2 WHERE id=?3",params![price,estimate.cost,id])?;
        if old_kind!=kind.trim(){
            tx.execute("DELETE FROM prosthesis_workflows WHERE prosthesis_id=?1",[id])?;
            super::snapshot(&tx,id,kind.trim())?;
        }
        tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Prix reconfirmé après modification',?2)",params![actor,format!("{} | {:?} → {} centimes",id,old_price,price)])?;
    }
    save_units(&tx,id,details)?;
    if plan_changed{super::material_plan::snapshot_material_plan(&tx,id,kind,material,&details.method,teeth)?;super::production_plan::snapshot_production_estimate(&tx,id,kind,material,&details.method,teeth)?;}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Prescription modifiée',?2)",params![actor,id.to_string()])?;tx.commit()
}

pub fn load_prostheses(path: &Path, order_id: i64) -> SqlResult<Vec<Prosthesis>> {
    let connection = open(path)?;
    let mut statement = connection.prepare(
        "SELECT p.id, p.kind, p.material, p.tooth_numbers, p.shade, p.technician,
                p.stage, p.batch, p.personnel_id, p.shade_system, p.material_brand,
                p.manufacturer, p.translucency, p.manufacturing_method, p.instructions,
                p.agreed_price_minor, p.estimated_cost_minor, w.steps,
                u.tooth, u.role, u.shade, u.notes, p.product_line, p.product_series, p.material_structure
         FROM prostheses p
         LEFT JOIN prosthesis_workflows w ON w.prosthesis_id = p.id
         LEFT JOIN prescription_units u ON u.prosthesis_id = p.id
         WHERE p.order_id = ?1
         ORDER BY p.id, u.tooth",
    )?;
    let mut rows = statement.query([order_id])?;
    let mut result: Vec<Prosthesis> = Vec::new();
    while let Some(row) = rows.next()? {
        let id = row.get(0)?;
        if result.last().map(|item| item.id) != Some(id) {
            result.push(Prosthesis {
                id,
                kind: row.get(1)?,
                material: row.get(2)?,
                teeth: row.get(3)?,
                shade: row.get(4)?,
                technician: row.get(5)?,
                stage: row.get(6)?,
                batch: row.get(7)?,
                personnel_id: row.get(8)?,
                details: crate::dental_catalogue::Details {
                    shade_system: row.get(9)?,
                    brand: row.get(10)?,
                    manufacturer: row.get(11)?,
                    translucency: row.get(12)?,
                    method: row.get(13)?,
                    instructions: row.get(14)?,
                    line: row.get(22)?, series: row.get(23)?, structure: row.get(24)?,
                    units: Default::default(),
                },
                agreed_price: row.get(15)?,
                estimated_cost: row.get(16)?,
                workflow: super::workflow::decode_steps(row.get(17)?)?,
            });
        }
        if let Some(tooth) = row.get::<_, Option<u8>>(18)? {
            let item = result.last_mut().expect("the current prosthesis was inserted above");
            item.details.units.insert(tooth, crate::dental_catalogue::ToothUnit {
                role: row.get(19)?,
                shade: row.get(20)?,
                notes: row.get(21)?,
            });
        }
    }
    Ok(result)
}
fn save_units(tx:&rusqlite::Transaction<'_>,id:i64,details:&crate::dental_catalogue::Details)->SqlResult<()>{
    tx.execute("DELETE FROM prescription_units WHERE prosthesis_id=?1",[id])?;
    for (tooth,unit) in &details.units{tx.execute("INSERT INTO prescription_units(prosthesis_id,tooth,role,shade,notes) VALUES(?1,?2,?3,?4,?5)",params![id,tooth,unit.role,unit.shade,unit.notes])?;}
    Ok(())
}

/// Confirm one actual ready item, within the selected order, with an atomic audit.
pub fn confirm_delivery(path:&Path,order:i64,id:i64,actor:&str)->SqlResult<()>{
    let mut c=open(path)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE username=?1 AND role='admin' AND active=1)",[actor],|r|r.get::<_,bool>(0))?{return Err(rusqlite::Error::InvalidQuery);}
    let steps=super::steps_for(&tx,id)?;
    if !steps.windows(2).any(|s|s[0]=="prete"&&s[1]=="livree"){return Err(rusqlite::Error::InvalidQuery);}
    if tx.execute("UPDATE prostheses SET stage='livree' WHERE id=?1 AND order_id=?2 AND stage='prete' AND EXISTS(SELECT 1 FROM orders WHERE id=?2 AND cancelled=0)",params![id,order])?!=1{return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("INSERT INTO stage_history(prosthesis_id,previous_stage,new_stage,reason) VALUES(?1,'prete','livree','Remise confirmée')",[id])?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Remise confirmée',?2)",params![actor,format!("commande #{order}, prothèse #{id}")])?;
    tx.commit()
}

pub fn advance(path: &Path, id: i64, expected: &str) -> SqlResult<()> {
    if expected=="finition" {return Err(rusqlite::Error::InvalidQuery);}
    let mut c = open(path)?;
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    // Reception may be recorded without a technician; starting production requires an active assignment.
    if expected=="reception"{
        let assigned:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM prostheses p JOIN personnel s ON s.id=p.personnel_id AND s.active=1 WHERE p.id=?1 AND p.stage='reception')",[id],|r|r.get(0))?;
        if !assigned{return Err(rusqlite::Error::InvalidQuery);}
    }
    let steps=super::steps_for(&tx,id)?;
    let next=steps.iter().position(|s|s==expected).and_then(|i|steps.get(i+1)).ok_or(rusqlite::Error::InvalidQuery)?;
    if tx.execute("UPDATE prostheses SET stage=?1 WHERE id=?2 AND stage=?3", params![next,id,expected])? != 1 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    tx.execute("INSERT INTO stage_history(prosthesis_id,previous_stage,new_stage) VALUES(?1,?2,?3)",params![id,expected,next])?;
    tx.commit()
}

#[derive(Debug, Clone)]
pub struct CatalogueItem {
    pub id: i64,
    pub kind: String,
    pub material: String,
    pub price_minor: i64,
    pub per_element:bool,pub material_cost:Option<i64>,pub labour_cost:Option<i64>,pub fixed_cost:Option<i64>,
    pub rules:Vec<super::pricing::TariffRule>,
}
pub fn load_catalogue(path: &Path) -> SqlResult<Vec<CatalogueItem>> {
    let c = open(path)?;
    let mut s = c.prepare("SELECT id,kind,material,price_minor,per_element,material_cost_minor,labour_cost_minor,fixed_cost_minor FROM catalogue ORDER BY kind,material")?;
    let rows = s.query_map([], |r| Ok(CatalogueItem {id:r.get(0)?,kind:r.get(1)?,material:r.get(2)?,price_minor:r.get(3)?,per_element:r.get(4)?,material_cost:r.get(5)?,labour_cost:r.get(6)?,fixed_cost:r.get(7)?,rules:Vec::new()}))?;
    let mut result:Vec<CatalogueItem>=rows.collect::<SqlResult<_>>()?;
    for item in &mut result{item.rules=super::pricing::load_rules(&c,item.id)?;}
    Ok(result)
}
pub fn add_catalogue(path: &Path, kind: &str, material: &str, price: i64) -> SqlResult<()> {
    super::pricing::save_tariff(path,None,kind,material,price,false,None,None,None)
}
pub fn parse_price(value: &str) -> Option<i64> {
    let value=value.trim().replace(',', ".");
    let (whole,frac)=value.split_once('.').unwrap_or((&value,""));
    if whole.is_empty() || !whole.bytes().all(|b|b.is_ascii_digit()) || frac.len()>2 || !frac.bytes().all(|b|b.is_ascii_digit()) {return None;}
    let whole=whole.parse::<i64>().ok()?;
    let cents=match frac.len(){0=>0,1=>frac.parse::<i64>().ok()?.checked_mul(10)?,_=>frac.parse::<i64>().ok()?};
    whole.checked_mul(100)?.checked_add(cents)
}
pub fn fdi_valid(teeth: &str) -> bool {
    let mut seen=std::collections::BTreeSet::new();
    teeth.split_whitespace().all(|s| {
        let b=s.as_bytes();
        b.len()==2 && (b'1'..=b'4').contains(&b[0]) && (b'1'..=b'8').contains(&b[1]) && seen.insert(s)
    })
}
#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub previous: Option<String>,
    pub next: String,
    pub changed_at: String,
    pub reason: String,
}
pub fn load_history(path: &Path, id: i64) -> SqlResult<Vec<HistoryEntry>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT previous_stage,new_stage,datetime(changed_at,'localtime'),reason FROM stage_history WHERE prosthesis_id=?1 ORDER BY id DESC")?;
    let rows=s.query_map([id],|r|Ok(HistoryEntry{previous:r.get(0)?,next:r.get(1)?,changed_at:r.get(2)?,reason:r.get(3)?}))?;
    let result=rows.collect();
    result
}
pub fn revise_due(path: &Path,id: i64,due: &str) -> SqlResult<()> {
    let c=open(path)?;
    if c.execute("UPDATE orders SET due_on=NULLIF(?1,'') WHERE id=?2",params![due.trim(),id])?!=1 {return Err(rusqlite::Error::QueryReturnedNoRows);}
    Ok(())
}
pub fn order_label(status: &str) -> &str {
    match status {"cancelled"=>"Annulée","empty"=>"Sans prothèse","delivered"=>"Livrée","ready"=>"Prête à livrer",_=>"En cours"}
}
pub fn quality_approve(path:&Path,id:i64,reason:&str)->SqlResult<()> {
    if reason.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
    transition(path,id,"finition","prete",reason)
}
fn transition(path:&Path,id:i64,from:&str,to:&str,reason:&str)->SqlResult<()> {
    let mut c=open(path)?;
    let tx=c.transaction()?;
    if tx.execute("UPDATE prostheses SET stage=?1 WHERE id=?2 AND stage=?3",params![to,id,from])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    tx.execute("INSERT INTO stage_history(prosthesis_id,previous_stage,new_stage,reason) VALUES(?1,?2,?3,?4)",params![id,from,to,reason.trim()])?;
    tx.commit()
}
pub fn rework(path:&Path,id:i64,from:&str,to:&str,reason:&str)->SqlResult<()> {
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let steps=super::steps_for(&tx,id)?;
    let current=steps.iter().position(|s|s==from).ok_or(rusqlite::Error::InvalidQuery)?;
    let target=steps.iter().position(|s|s==to).ok_or(rusqlite::Error::InvalidQuery)?;
    if reason.trim().is_empty()||from=="livree"||target>=current||target==0{return Err(rusqlite::Error::InvalidQuery);}
    if tx.execute("UPDATE prostheses SET stage=?1 WHERE id=?2 AND stage=?3",params![to,id,from])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    tx.execute("INSERT INTO stage_history(prosthesis_id,previous_stage,new_stage,reason) VALUES(?1,?2,?3,?4)",params![id,from,to,reason.trim()])?;tx.commit()
}
pub fn save_trace(path:&Path,id:i64,expected:&str,batch:&str,technician:&str)->SqlResult<()> {
    let mut c=open(path)?;
    let tx=c.transaction()?;
    if tx.execute("UPDATE prostheses SET batch=?1,technician=CASE WHEN personnel_id IS NULL THEN ?2 ELSE technician END WHERE id=?3 AND stage=?4 AND stage NOT IN ('prete','livree')",params![batch.trim(),technician.trim(),id,expected])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    tx.execute("INSERT INTO trace_history(prosthesis_id,batch,technician) SELECT id,batch,technician FROM prostheses WHERE id=?1",params![id])?;
    tx.commit()
}

pub fn edit_order_metadata(path:&Path,id:i64,received:&str,due:&str,patient:&str,notes:&str,actor:&str)->SqlResult<()>{
    if !crate::date_valid(received)||(!due.is_empty()&&(!crate::date_valid(due)||due<received))||patient.chars().count()>120||patient.chars().any(char::is_control){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let dentist_id:i64=tx.query_row("SELECT dentist_id FROM orders WHERE id=?1",[id],|r|r.get(0))?;
    let patient_id:Option<i64>=tx.query_row("SELECT patient_id FROM orders WHERE id=?1",[id],|r|r.get(0))?;
    let reference=patient.trim();
    if let Some(selected)=patient_id.filter(|_|!reference.is_empty()){
        let alias:Option<i64>=tx.query_row("SELECT patient_id FROM patient_aliases WHERE dentist_id=?1 AND reference=?2",params![dentist_id,reference],|r|r.get(0)).optional()?;
        match alias{
            Some(existing) if existing!=selected=>return Err(rusqlite::Error::InvalidQuery),
            Some(_)=>{},
            None=>{tx.execute("INSERT INTO patient_aliases(patient_id,dentist_id,reference,source) VALUES(?1,?2,?3,'manual')",params![selected,dentist_id,reference])?;}
        }
    }
    let resolved=patient_id.or(tx.query_row("SELECT patient_id FROM patient_aliases WHERE dentist_id=?1 AND reference=?2",params![dentist_id,reference],|r|r.get::<_,Option<i64>>(0)).optional()?.flatten());
    if tx.execute("UPDATE orders SET received_on=?1,due_on=NULLIF(?2,''),patient_ref=?3,patient_id=?4,notes=?5 WHERE id=?6 AND NOT EXISTS(SELECT 1 FROM invoice_orders WHERE order_id=?6) AND NOT EXISTS(SELECT 1 FROM prostheses WHERE order_id=?6 AND stage='livree')",params![received,due,reference,resolved,notes.trim(),id])?!=1{return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Commande modifiée',?2)",params![actor,id.to_string()])?;tx.commit()
}

fn current_inspection(tx:&rusqlite::Transaction<'_>,id:i64,shown:&[super::ReferenceEntry],quality:bool)->SqlResult<Vec<super::ReferenceEntry>>{
    let kind:String=tx.query_row("SELECT kind FROM prostheses WHERE id=?1",[id],|r|r.get(0))?;
    let mut stmt=tx.prepare("SELECT id,category,label,active FROM dental_reference WHERE active=1 ORDER BY category,label COLLATE NOCASE,id")?;
    let rows=stmt.query_map([],|r|Ok(super::ReferenceEntry{id:r.get(0)?,category:r.get(1)?,label:r.get(2)?,active:r.get(3)?}))?;
    let live=rows.collect::<SqlResult<Vec<_>>>()?.into_iter().filter(|e|super::inspection_category_applies(&e.category,&kind,quality)).collect::<Vec<_>>();
    let expected=super::inspection_options(shown,&kind,quality);
    if expected.len()!=live.len()||live.iter().any(|e|!expected.iter().any(|v|v.id==e.id&&v.label==e.label&&v.category==e.category)){return Err(rusqlite::Error::InvalidQuery);}
    Ok(live)
}
pub fn quality_approve_checked(path:&Path,id:i64,shown:&[super::ReferenceEntry],answers:&std::collections::BTreeMap<i64,bool>,note:&str,actor:&str)->SqlResult<()>{
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let live=current_inspection(&tx,id,shown,true)?;
    if answers.len()!=live.len()||live.iter().any(|e|!answers.contains_key(&e.id))||((live.is_empty()||answers.values().any(|v|!*v))&&note.trim().is_empty()){return Err(rusqlite::Error::InvalidQuery);}
    let mut lines=vec![format!("Contrôle qualité — {}",actor)];
    for e in live{lines.push(format!("{} : {}",e.label,if answers[&e.id]{"Conforme"}else{"Non applicable"}));}
    if !note.trim().is_empty(){lines.push(format!("Observations : {}",note.trim()));}
    if tx.execute("UPDATE prostheses SET stage='prete' WHERE id=?1 AND stage='finition'",[id])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    tx.execute("INSERT INTO stage_history(prosthesis_id,previous_stage,new_stage,reason) VALUES(?1,'finition','prete',?2)",params![id,lines.join("\n")])?;
    tx.commit()
}
pub fn rework_checked(path:&Path,id:i64,from:&str,to:&str,shown:&[super::ReferenceEntry],answers:&std::collections::BTreeSet<i64>,note:&str,actor:&str)->SqlResult<()>{
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let live=current_inspection(&tx,id,shown,false)?;
    if answers.iter().any(|id|!live.iter().any(|e|e.id==*id))||(answers.is_empty()&&note.trim().is_empty()){return Err(rusqlite::Error::InvalidQuery);}
    let steps=super::steps_for(&tx,id)?;
    let current=steps.iter().position(|s|s==from).ok_or(rusqlite::Error::InvalidQuery)?;
    let target=steps.iter().position(|s|s==to).ok_or(rusqlite::Error::InvalidQuery)?;
    if from=="livree"||target>=current||target==0{return Err(rusqlite::Error::InvalidQuery);}
    let mut lines=vec![format!("Retouche — {}",actor)];
    for e in live.iter().filter(|e|answers.contains(&e.id)){lines.push(e.label.clone());}
    if !note.trim().is_empty(){lines.push(format!("Observations : {}",note.trim()));}
    if tx.execute("UPDATE prostheses SET stage=?1 WHERE id=?2 AND stage=?3",params![to,id,from])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    tx.execute("INSERT INTO stage_history(prosthesis_id,previous_stage,new_stage,reason) VALUES(?1,?2,?3,?4)",params![id,from,to,lines.join("\n")])?;
    tx.commit()
}
