use rusqlite::{params, Connection, Result as SqlResult};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Dentist {
    pub id: i64,
    pub name: String,
}

pub fn database_path() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .ok_or("LOCALAPPDATA introuvable : Windows 10/11 requis")?;
    Ok(PathBuf::from(base)
        .join("Novalab")
        .join("data")
        .join("novalab.db"))
}

pub(crate) fn open(path: &Path) -> SqlResult<Connection> {
    let c = Connection::open(path)?;
    c.pragma_update(None, "foreign_keys", "ON")?;
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(c)
}

pub fn initialize(path: &Path) -> SqlResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|_| rusqlite::Error::InvalidPath(parent.to_path_buf()))?;
    }
    let mut connection = open(path)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.execute_batch(
        "BEGIN;
         CREATE TABLE IF NOT EXISTS schema_version (
             version INTEGER NOT NULL
         );
         INSERT INTO schema_version(version)
         SELECT 1 WHERE NOT EXISTS (SELECT 1 FROM schema_version);
         CREATE TABLE IF NOT EXISTS dentists (
             id INTEGER PRIMARY KEY,
             name TEXT NOT NULL CHECK(length(trim(name)) > 0),
             created_at TEXT NOT NULL DEFAULT (datetime('now'))
         );
         CREATE TABLE IF NOT EXISTS orders (
             id INTEGER PRIMARY KEY,
             reference TEXT NOT NULL UNIQUE,
             dentist_id INTEGER NOT NULL REFERENCES dentists(id) ON DELETE RESTRICT,
             received_on TEXT NOT NULL,
             due_on TEXT,
             notes TEXT NOT NULL DEFAULT ''
         );
         CREATE TABLE IF NOT EXISTS prostheses (
             id INTEGER PRIMARY KEY,
             order_id INTEGER NOT NULL REFERENCES orders(id) ON DELETE RESTRICT,
             kind TEXT NOT NULL,
             material TEXT NOT NULL DEFAULT '',
             tooth_numbers TEXT NOT NULL DEFAULT '',
             shade TEXT NOT NULL DEFAULT '',
             stage TEXT NOT NULL DEFAULT 'reception',
             technician TEXT NOT NULL DEFAULT ''
         );
         CREATE TABLE IF NOT EXISTS stage_history (
             id INTEGER PRIMARY KEY,
             prosthesis_id INTEGER NOT NULL REFERENCES prostheses(id) ON DELETE RESTRICT,
             previous_stage TEXT,
             new_stage TEXT NOT NULL,
             changed_at TEXT NOT NULL DEFAULT (datetime('now'))
         );
         CREATE TABLE IF NOT EXISTS catalogue (
             id INTEGER PRIMARY KEY,
             kind TEXT NOT NULL CHECK(length(trim(kind))>0),
             material TEXT NOT NULL DEFAULT '',
             price_minor INTEGER NOT NULL CHECK(price_minor>=0),
             UNIQUE(kind,material)
         );
         UPDATE schema_version SET version=2 WHERE version=1;
         COMMIT;"
    )?;
    let tx=connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let version:i64=tx.query_row("SELECT version FROM schema_version",[],|r|r.get(0))?;
    if version==2 {
        tx.execute_batch("ALTER TABLE prostheses ADD COLUMN batch TEXT NOT NULL DEFAULT '';
            ALTER TABLE stage_history ADD COLUMN reason TEXT NOT NULL DEFAULT '';
            CREATE TABLE trace_history (
                id INTEGER PRIMARY KEY,
                prosthesis_id INTEGER NOT NULL REFERENCES prostheses(id),
                batch TEXT NOT NULL, technician TEXT NOT NULL,
                changed_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            UPDATE schema_version SET version=3;")?;
    } else if version!=3 && version!=4 && version!=5 && version!=6 && version!=7 && version!=8 && version!=9 && version!=10 && version!=11 && version!=12 && version!=13 && version!=14 {return Err(rusqlite::Error::InvalidQuery);}
    if version<=3 {
        tx.execute_batch("CREATE TABLE invoices (
            id INTEGER PRIMARY KEY, order_id INTEGER NOT NULL UNIQUE REFERENCES orders(id),
            number TEXT NOT NULL UNIQUE, client_name TEXT NOT NULL,
            order_reference TEXT NOT NULL, issued_on TEXT NOT NULL,
            total_minor INTEGER NOT NULL CHECK(total_minor>=0)
        );
        CREATE TABLE invoice_lines (
            id INTEGER PRIMARY KEY, invoice_id INTEGER NOT NULL REFERENCES invoices(id),
            prosthesis_id INTEGER NOT NULL UNIQUE REFERENCES prostheses(id),
            description TEXT NOT NULL, amount_minor INTEGER NOT NULL CHECK(amount_minor>=0)
        );
        CREATE TABLE payments (
            id INTEGER PRIMARY KEY, invoice_id INTEGER NOT NULL REFERENCES invoices(id),
            amount_minor INTEGER NOT NULL CHECK(amount_minor>0),
            method TEXT NOT NULL, reference TEXT NOT NULL DEFAULT '',
            paid_on TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE preferences (key TEXT PRIMARY KEY,value TEXT NOT NULL);
        UPDATE schema_version SET version=4;")?;
    }
    if version<=4 {
        tx.execute_batch("CREATE TABLE client_prices (
            dentist_id INTEGER NOT NULL REFERENCES dentists(id),
            catalogue_id INTEGER NOT NULL REFERENCES catalogue(id),
            price_minor INTEGER NOT NULL CHECK(price_minor>=0),
            PRIMARY KEY(dentist_id,catalogue_id)
        );
        CREATE TABLE expenses (
            id INTEGER PRIMARY KEY,
            category TEXT NOT NULL,
            description TEXT NOT NULL,
            amount_minor INTEGER NOT NULL CHECK(amount_minor>0),
            spent_on TEXT NOT NULL
        );
        UPDATE schema_version SET version=5;")?;
    }
    if version<=5 {
        tx.execute_batch("CREATE TABLE stock_items (
            id INTEGER PRIMARY KEY, name TEXT NOT NULL, unit TEXT NOT NULL,
            threshold INTEGER NOT NULL CHECK(threshold>=0), UNIQUE(name,unit)
        );
        CREATE TABLE stock_lots (
            id INTEGER PRIMARY KEY, item_id INTEGER NOT NULL REFERENCES stock_items(id),
            batch TEXT NOT NULL, expiry TEXT NOT NULL DEFAULT '',
            balance INTEGER NOT NULL DEFAULT 0 CHECK(balance>=0), UNIQUE(item_id,batch)
        );
        CREATE TABLE stock_movements (
            id INTEGER PRIMARY KEY, lot_id INTEGER NOT NULL REFERENCES stock_lots(id),
            delta INTEGER NOT NULL CHECK(delta<>0), reason TEXT NOT NULL,
            prosthesis_id INTEGER REFERENCES prostheses(id),
            changed_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE INDEX stock_movement_lot ON stock_movements(lot_id);
        UPDATE schema_version SET version=6;")?;
    }
    if version<=6 {
        tx.execute_batch("CREATE TABLE personnel (
            id INTEGER PRIMARY KEY, name TEXT NOT NULL CHECK(length(trim(name))>0),
            specialty TEXT NOT NULL DEFAULT '', active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        ALTER TABLE prostheses ADD COLUMN personnel_id INTEGER REFERENCES personnel(id);
        CREATE TABLE personnel_assignments (
            id INTEGER PRIMARY KEY, prosthesis_id INTEGER NOT NULL REFERENCES prostheses(id),
            personnel_id INTEGER REFERENCES personnel(id), assigned_name TEXT NOT NULL,
            changed_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        UPDATE schema_version SET version=7;")?;
    }
    if version<=7 {
        tx.execute_batch("CREATE TABLE accounts (
            id INTEGER PRIMARY KEY, username TEXT NOT NULL UNIQUE COLLATE NOCASE,
            password_hash TEXT NOT NULL, role TEXT NOT NULL CHECK(role IN ('admin','secretary','technician')),
            active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1))
        );
        UPDATE schema_version SET version=8;")?;
    }
    if version<=8 {
        tx.execute_batch("CREATE TABLE audit_log (id INTEGER PRIMARY KEY, actor TEXT NOT NULL, action TEXT NOT NULL, target TEXT NOT NULL DEFAULT '', changed_at TEXT NOT NULL DEFAULT (datetime('now')));
        ALTER TABLE accounts ADD COLUMN session_version INTEGER NOT NULL DEFAULT 0;
        UPDATE schema_version SET version=9;")?;
    }
    if version<=9 {
        tx.execute_batch("CREATE TABLE legacy_client_map (
            source TEXT NOT NULL, legacy_id INTEGER NOT NULL,
            dentist_id INTEGER NOT NULL UNIQUE REFERENCES dentists(id),
            imported_name TEXT NOT NULL,
            imported_at TEXT NOT NULL DEFAULT (datetime('now')),
            PRIMARY KEY(source,legacy_id)
        );
        UPDATE schema_version SET version=10;")?;
    }
    if version<=10 {
        tx.execute_batch("CREATE TABLE legacy_product_map (
            source TEXT NOT NULL, legacy_id INTEGER NOT NULL,
            catalogue_id INTEGER NOT NULL UNIQUE REFERENCES catalogue(id),
            snapshot TEXT NOT NULL, PRIMARY KEY(source,legacy_id)
        );
        CREATE TABLE legacy_order_map (
            source TEXT NOT NULL, legacy_id INTEGER NOT NULL,
            order_id INTEGER NOT NULL UNIQUE REFERENCES orders(id),
            snapshot TEXT NOT NULL, PRIMARY KEY(source,legacy_id)
        );
        UPDATE schema_version SET version=11;")?;
    }
    if version<=11 {
        tx.execute_batch("CREATE TABLE legacy_invoice_map (
            source TEXT NOT NULL, legacy_id INTEGER NOT NULL,
            invoice_id INTEGER NOT NULL UNIQUE REFERENCES invoices(id),
            snapshot TEXT NOT NULL, expected_balance INTEGER NOT NULL CHECK(expected_balance>=0),
            PRIMARY KEY(source,legacy_id)
        );
        CREATE TABLE legacy_payment_map (
            source TEXT NOT NULL, legacy_id INTEGER NOT NULL,
            payment_id INTEGER NOT NULL UNIQUE REFERENCES payments(id),
            snapshot TEXT NOT NULL, PRIMARY KEY(source,legacy_id)
        );
        CREATE TABLE legacy_invoice_details (
            invoice_id INTEGER PRIMARY KEY REFERENCES invoices(id),
            description TEXT NOT NULL, amount_minor INTEGER NOT NULL CHECK(amount_minor>=0)
        );
        UPDATE schema_version SET version=12;")?;
    }
    if version<=12 {
        tx.execute_batch("CREATE TABLE legacy_expense_map (
            source TEXT NOT NULL, legacy_id INTEGER NOT NULL,
            expense_id INTEGER NOT NULL UNIQUE REFERENCES expenses(id),
            snapshot TEXT NOT NULL, PRIMARY KEY(source,legacy_id)
        );
        CREATE TABLE legacy_stock_map (
            source TEXT NOT NULL, legacy_id INTEGER NOT NULL,
            lot_id INTEGER NOT NULL UNIQUE REFERENCES stock_lots(id),
            snapshot TEXT NOT NULL, PRIMARY KEY(source,legacy_id)
        );
        UPDATE schema_version SET version=13;")?;
    }
    if version<=13 {
        tx.execute_batch("CREATE TABLE legacy_prosthesis_map (
            source TEXT NOT NULL, legacy_id INTEGER NOT NULL,
            prosthesis_id INTEGER NOT NULL UNIQUE REFERENCES prostheses(id),
            snapshot TEXT NOT NULL, PRIMARY KEY(source,legacy_id)
        );
        CREATE TABLE agenda (
            id INTEGER PRIMARY KEY, title TEXT NOT NULL,
            event_date TEXT NOT NULL, event_time TEXT NOT NULL DEFAULT '',
            done INTEGER NOT NULL DEFAULT 0 CHECK(done IN (0,1))
        );
        CREATE TABLE legacy_agenda_map (
            source TEXT NOT NULL, legacy_id INTEGER NOT NULL,
            agenda_id INTEGER NOT NULL UNIQUE REFERENCES agenda(id),
            snapshot TEXT NOT NULL, PRIMARY KEY(source,legacy_id)
        );
        UPDATE schema_version SET version=14;")?;
    }
    tx.commit()?;
    Ok(())
}
#[derive(Debug,Clone)]
pub struct AgendaEntry {pub id:i64,pub title:String,pub date:String,pub time:String,pub done:bool}
pub fn load_agenda(path:&Path)->SqlResult<Vec<AgendaEntry>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT id,title,event_date,event_time,done FROM agenda ORDER BY done,event_date,event_time,id")?;
    let rows=s.query_map([],|r|Ok(AgendaEntry{id:r.get(0)?,title:r.get(1)?,date:r.get(2)?,time:r.get(3)?,done:r.get(4)?}))?;
    rows.collect()
}
pub fn add_agenda(path:&Path,title:&str,date:&str,time:&str)->SqlResult<()>{
    if title.trim().is_empty()||date.is_empty()||!crate::date_valid(date)||!crate::valid_time(time){return Err(rusqlite::Error::InvalidQuery);}
    open(path)?.execute("INSERT INTO agenda(title,event_date,event_time) VALUES(?1,?2,?3)",params![title.trim(),date,time])?;
    Ok(())
}
pub fn complete_agenda(path:&Path,id:i64,done:bool)->SqlResult<()>{
    if open(path)?.execute("UPDATE agenda SET done=?1 WHERE id=?2",params![done,id])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    Ok(())
}
pub fn audit(path:&Path,actor:&str,action:&str,target:&str)->SqlResult<()> {
    open(path)?.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,?2,?3)",params![actor,action,target])?;
    Ok(())
}
pub fn audit_entries(path:&Path)->SqlResult<Vec<String>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT datetime(changed_at,'localtime')||' | '||actor||' | '||action||' | '||target FROM audit_log ORDER BY id DESC LIMIT 200")?;
    let rows=s.query_map([],|r|r.get(0))?;
    let result=rows.collect();result
}
pub fn daily_backup_enabled(path:&Path)->SqlResult<bool>{
    open(path)?.query_row("SELECT COALESCE((SELECT value='1' FROM preferences WHERE key='daily_backup'),1)",[],|r|r.get(0))
}
pub fn set_daily_backup(path:&Path,enabled:bool)->SqlResult<()>{
    open(path)?.execute("INSERT INTO preferences(key,value) VALUES('daily_backup',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[if enabled{"1"}else{"0"}])?;
    Ok(())
}
pub fn add_dentist(path: &Path, name: &str) -> SqlResult<()> {
    let connection = open(path)?;
    connection.execute("INSERT INTO dentists(name) VALUES (?1)", params![name.trim()])?;
    Ok(())
}

pub fn load_dentists(path: &Path) -> SqlResult<Vec<Dentist>> {
    let connection = open(path)?;
    let mut statement = connection.prepare("SELECT id, name FROM dentists ORDER BY name, id")?;
    let rows = statement.query_map([], |row| {
        Ok(Dentist { id: row.get(0)?, name: row.get(1)? })
    })?;
    let dentists = rows.collect::<SqlResult<Vec<Dentist>>>()?;
    Ok(dentists)
}


#[derive(Debug, Clone)]
pub struct Order {
    pub id: i64,
    pub reference: String,
    pub dentist: String,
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
}

pub const STAGES: [&str; 7] = ["reception", "preparation", "fabrication", "essayage", "finition", "prete", "livree"];
pub fn stage_label(stage: &str) -> &str {
    match stage {
        "reception" => "Réception", "preparation" => "Préparation",
        "fabrication" => "Fabrication", "essayage" => "Essayage",
        "finition" => "Finition / contrôle", "prete" => "Prête à livrer",
        "livree" => "Livrée", _ => "Inconnu",
    }
}

pub fn add_order(path: &Path, reference: &str, dentist_id: i64, due: &str, notes: &str) -> SqlResult<()> {
    let c = open(path)?;
    c.execute("INSERT INTO orders(reference,dentist_id,received_on,due_on,notes) VALUES(?1,?2,date('now','localtime'),NULLIF(?3,''),?4)", params![reference.trim(),dentist_id,due.trim(),notes.trim()])?;
    Ok(())
}

pub fn load_orders(path: &Path) -> SqlResult<Vec<Order>> {
    let c = open(path)?;
    let mut s = c.prepare("SELECT o.id,o.reference,d.name,COALESCE(o.due_on,''), CASE WHEN COUNT(p.id)=0 THEN 'empty' WHEN SUM(p.stage='livree')=COUNT(p.id) THEN 'delivered' WHEN SUM(p.stage IN ('prete','livree'))=COUNT(p.id) THEN 'ready' ELSE 'active' END, COALESCE(o.due_on<date('now','localtime'),0) AND (COUNT(p.id)=0 OR SUM(p.stage='livree')<COUNT(p.id)), COALESCE(o.due_on=date('now','localtime'),0) AND (COUNT(p.id)=0 OR SUM(p.stage='livree')<COUNT(p.id)), COUNT(p.id), COALESCE(SUM(p.stage='livree'),0) FROM orders o JOIN dentists d ON d.id=o.dentist_id LEFT JOIN prostheses p ON p.order_id=o.id GROUP BY o.id ORDER BY o.due_on IS NULL,o.due_on,o.id DESC")?;
    let rows = s.query_map([], |r| Ok(Order{id:r.get(0)?,reference:r.get(1)?,dentist:r.get(2)?,due:r.get(3)?,status:r.get(4)?,overdue:r.get(5)?,today:r.get(6)?,total:r.get(7)?,delivered:r.get(8)?}))?;
    let result = rows.collect();
    result
}

pub fn add_prosthesis(path: &Path, order_id: i64, kind: &str, material: &str, teeth: &str, shade: &str, technician: &str) -> SqlResult<()> {
    let mut c = open(path)?;
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let invoiced:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM invoices WHERE order_id=?1)",[order_id],|r|r.get(0))?;
    if invoiced{return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("INSERT INTO prostheses(order_id,kind,material,tooth_numbers,shade,technician) VALUES(?1,?2,?3,?4,?5,?6)",params![order_id,kind.trim(),material.trim(),teeth.trim(),shade.trim(),technician.trim()])?;
    let id = tx.last_insert_rowid();
    tx.execute("INSERT INTO stage_history(prosthesis_id,new_stage) VALUES(?1,'reception')",[id])?;
    tx.commit()
}

pub fn load_prostheses(path: &Path, order_id: i64) -> SqlResult<Vec<Prosthesis>> {
    let c = open(path)?;
    let mut s = c.prepare("SELECT id,kind,material,tooth_numbers,shade,technician,stage,batch,personnel_id FROM prostheses WHERE order_id=?1 ORDER BY id")?;
    let rows = s.query_map([order_id], |r| Ok(Prosthesis{id:r.get(0)?,kind:r.get(1)?,material:r.get(2)?,teeth:r.get(3)?,shade:r.get(4)?,technician:r.get(5)?,stage:r.get(6)?,batch:r.get(7)?,personnel_id:r.get(8)?}))?;
    let result = rows.collect();
    result
}

pub fn advance(path: &Path, id: i64, expected: &str) -> SqlResult<()> {
    if expected=="finition" {return Err(rusqlite::Error::InvalidQuery);}
    let next = STAGES.iter().position(|s| *s == expected).and_then(|i| STAGES.get(i+1)).ok_or(rusqlite::Error::InvalidQuery)?;
    let mut c = open(path)?;
    let tx = c.transaction()?;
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
}
pub fn load_catalogue(path: &Path) -> SqlResult<Vec<CatalogueItem>> {
    let c = open(path)?;
    let mut s = c.prepare("SELECT id,kind,material,price_minor FROM catalogue ORDER BY kind,material")?;
    let rows = s.query_map([], |r| Ok(CatalogueItem {id:r.get(0)?,kind:r.get(1)?,material:r.get(2)?,price_minor:r.get(3)?}))?;
    let result = rows.collect();
    result
}
pub fn add_catalogue(path: &Path, kind: &str, material: &str, price: i64) -> SqlResult<()> {
    let c = open(path)?;
    c.execute("INSERT INTO catalogue(kind,material,price_minor) VALUES(?1,?2,?3)",params![kind.trim(),material.trim(),price])?;
    Ok(())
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
    match status {"empty"=>"Sans prothèse","delivered"=>"Livrée","ready"=>"Prête à livrer",_=>"En cours"}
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
    let current=STAGES.iter().position(|s|*s==from).ok_or(rusqlite::Error::InvalidQuery)?;
    let target=STAGES.iter().position(|s|*s==to).ok_or(rusqlite::Error::InvalidQuery)?;
    if reason.trim().is_empty() || current>=6 || target>=current || target==0 {return Err(rusqlite::Error::InvalidQuery);}
    transition(path,id,from,to,reason)
}
pub fn save_trace(path:&Path,id:i64,expected:&str,batch:&str,technician:&str)->SqlResult<()> {
    let mut c=open(path)?;
    let tx=c.transaction()?;
    if tx.execute("UPDATE prostheses SET batch=?1,technician=CASE WHEN personnel_id IS NULL THEN ?2 ELSE technician END WHERE id=?3 AND stage=?4 AND stage NOT IN ('prete','livree')",params![batch.trim(),technician.trim(),id,expected])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    tx.execute("INSERT INTO trace_history(prosthesis_id,batch,technician) SELECT id,batch,technician FROM prostheses WHERE id=?1",params![id])?;
    tx.commit()
}
#[derive(Debug,Clone)]
pub struct Invoice {
    pub id:i64, pub order_id:i64, pub number:String, pub client:String,
    pub reference:String, pub date:String, pub total:i64, pub paid:i64,
}
#[derive(Debug,Clone)]
pub struct InvoiceDetail {pub description:String,pub amount:i64}
#[derive(Debug,Clone)]
pub struct Payment {pub amount:i64,pub method:String,pub reference:String,pub date:String}
pub fn load_invoices(path:&Path)->SqlResult<Vec<Invoice>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT i.id,i.order_id,i.number,i.client_name,i.order_reference,i.issued_on,i.total_minor,COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0) FROM invoices i ORDER BY i.id DESC")?;
    let rows=s.query_map([],|r|Ok(Invoice{id:r.get(0)?,order_id:r.get(1)?,number:r.get(2)?,client:r.get(3)?,reference:r.get(4)?,date:r.get(5)?,total:r.get(6)?,paid:r.get(7)?}))?;
    let result=rows.collect();result
}
pub fn invoice_details(path:&Path,id:i64)->SqlResult<Vec<InvoiceDetail>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT description,amount_minor FROM invoice_lines WHERE invoice_id=?1 UNION ALL SELECT description,amount_minor FROM legacy_invoice_details WHERE invoice_id=?1")?;
    let rows=s.query_map([id],|r|Ok(InvoiceDetail{description:r.get(0)?,amount:r.get(1)?}))?;
    let result=rows.collect();result
}
pub fn load_payments(path:&Path,id:i64)->SqlResult<Vec<Payment>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT amount_minor,method,reference,CASE WHEN length(paid_on)=10 THEN paid_on ELSE datetime(paid_on,'localtime') END FROM payments WHERE invoice_id=?1 ORDER BY id DESC")?;
    let rows=s.query_map([id],|r|Ok(Payment{amount:r.get(0)?,method:r.get(1)?,reference:r.get(2)?,date:r.get(3)?}))?;
    let result=rows.collect();result
}
pub fn issue_invoice(path:&Path,order_id:i64,number:&str)->SqlResult<()> {
    if number.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let legacy:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM legacy_order_map WHERE order_id=?1)",[order_id],|r|r.get(0))?;
    if legacy{return Err(rusqlite::Error::InvalidQuery);}
    let (client,reference):(String,String)=tx.query_row("SELECT d.name,o.reference FROM orders o JOIN dentists d ON d.id=o.dentist_id WHERE o.id=?1",[order_id],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let lines:Vec<(i64,String,Option<i64>,String)>={
        let mut s=tx.prepare("SELECT p.id,p.kind||' / '||p.material||' / Dents: '||p.tooth_numbers,COALESCE(cp.price_minor,c.price_minor),p.stage FROM prostheses p JOIN orders o ON o.id=p.order_id LEFT JOIN catalogue c ON c.kind=p.kind AND c.material=p.material LEFT JOIN client_prices cp ON cp.catalogue_id=c.id AND cp.dentist_id=o.dentist_id WHERE p.order_id=?1 ORDER BY p.id")?;
        let rows=s.query_map([order_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
        rows.collect::<SqlResult<Vec<_>>>()?
    };
    if lines.is_empty() || lines.iter().any(|l|l.2.is_none() || l.3!="livree"){return Err(rusqlite::Error::InvalidQuery);}
    let total=lines.iter().try_fold(0i64,|sum,l|sum.checked_add(l.2.unwrap_or(0))).ok_or(rusqlite::Error::InvalidQuery)?;
    tx.execute("INSERT INTO invoices(order_id,number,client_name,order_reference,issued_on,total_minor) VALUES(?1,?2,?3,?4,date('now','localtime'),?5)",params![order_id,number.trim(),client,reference,total])?;
    let id=tx.last_insert_rowid();
    for (p,description,price,_) in lines {
        tx.execute("INSERT INTO invoice_lines(invoice_id,prosthesis_id,description,amount_minor) VALUES(?1,?2,?3,?4)",params![id,p,description,price])?;
    }
    tx.commit()
}
pub fn record_payment(path:&Path,invoice:i64,amount:i64,method:&str,reference:&str)->SqlResult<()> {
    if amount<=0 || !["Espèces","Virement","Chèque","Autre"].contains(&method){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let pending:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM legacy_invoice_map m JOIN invoices i ON i.id=m.invoice_id WHERE i.id=?1 AND i.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0)<>m.expected_balance AND NOT EXISTS(SELECT 1 FROM payments p WHERE p.invoice_id=i.id AND NOT EXISTS(SELECT 1 FROM legacy_payment_map l WHERE l.payment_id=p.id)))",[invoice],|r|r.get(0))?;
    if pending{return Err(rusqlite::Error::InvalidQuery);}
    let remaining:i64=tx.query_row("SELECT i.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0) FROM invoices i WHERE i.id=?1",[invoice],|r|r.get(0))?;
    if amount>remaining{return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("INSERT INTO payments(invoice_id,amount_minor,method,reference) VALUES(?1,?2,?3,?4)",params![invoice,amount,method,reference.trim()])?;
    tx.commit()
}
pub fn get_money_mode(path:&Path)->SqlResult<String> {
    let c=open(path)?;
    c.query_row("SELECT COALESCE((SELECT value FROM preferences WHERE key='money_mode'),'dzd')",[],|r|r.get(0))
}
pub fn set_money_mode(path:&Path,mode:&str)->SqlResult<()> {
    if !["dzd","centimes","both"].contains(&mode){return Err(rusqlite::Error::InvalidQuery);}
    let c=open(path)?;
    c.execute("INSERT INTO preferences(key,value) VALUES('money_mode',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[mode])?;
    Ok(())
}
pub fn money(amount:i64,mode:&str)->String {
    fn grouped(n:u64)->String {
        let s=n.to_string();
        let mut out=String::new();
        for (i,c) in s.chars().enumerate(){if i>0 && (s.len()-i)%3==0{out.push(' ');}out.push(c);}
        out
    }
    let sign=if amount<0{"-"}else{""};
    let n=amount.unsigned_abs();
    let dzd=format!("{sign}{},{:02} DA",grouped(n/100),n%100);
    let cents=format!("{sign}{} centimes",grouped(n));
    match mode {"centimes"=>cents,"both"=>format!("{dzd} ({cents})"),_=>dzd}
}
#[derive(Debug,Clone)]
pub struct ClientPrice {pub dentist_id:i64,pub catalogue_id:i64,pub dentist:String,pub item:String,pub amount:i64}
pub fn client_prices(path:&Path)->SqlResult<Vec<ClientPrice>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT d.id,c.id,d.name,c.kind||' / '||c.material,p.price_minor FROM client_prices p JOIN dentists d ON d.id=p.dentist_id JOIN catalogue c ON c.id=p.catalogue_id ORDER BY d.name,c.kind,c.material")?;
    let rows=s.query_map([],|r|Ok(ClientPrice{dentist_id:r.get(0)?,catalogue_id:r.get(1)?,dentist:r.get(2)?,item:r.get(3)?,amount:r.get(4)?}))?;
    let result=rows.collect();result
}
pub fn save_client_price(path:&Path,dentist:i64,item:i64,amount:i64)->SqlResult<()> {
    let c=open(path)?;
    c.execute("INSERT INTO client_prices(dentist_id,catalogue_id,price_minor) VALUES(?1,?2,?3) ON CONFLICT(dentist_id,catalogue_id) DO UPDATE SET price_minor=excluded.price_minor",params![dentist,item,amount])?;
    Ok(())
}
pub fn remove_client_price(path:&Path,dentist:i64,item:i64)->SqlResult<()> {
    let c=open(path)?;
    c.execute("DELETE FROM client_prices WHERE dentist_id=?1 AND catalogue_id=?2",params![dentist,item])?;
    Ok(())
}
#[derive(Debug,Clone)]
pub struct Expense {pub category:String,pub description:String,pub amount:i64,pub date:String}
pub fn add_expense(path:&Path,category:&str,description:&str,amount:i64,date:&str)->SqlResult<()> {
    if category.trim().is_empty() || description.trim().is_empty() || amount<=0{return Err(rusqlite::Error::InvalidQuery);}
    let c=open(path)?;
    c.execute("INSERT INTO expenses(category,description,amount_minor,spent_on) VALUES(?1,?2,?3,COALESCE(NULLIF(?4,''),date('now','localtime')))",params![category.trim(),description.trim(),amount,date.trim()])?;
    Ok(())
}
pub fn load_expenses(path:&Path)->SqlResult<Vec<Expense>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT category,description,amount_minor,spent_on FROM expenses ORDER BY spent_on DESC,id DESC")?;
    let rows=s.query_map([],|r|Ok(Expense{category:r.get(0)?,description:r.get(1)?,amount:r.get(2)?,date:r.get(3)?}))?;
    let result=rows.collect();result
}
#[derive(Debug,Clone,Default)]
pub struct Finance {pub billed:i64,pub received:i64,pub outstanding:i64,pub expenses:i64}
pub fn finance(path:&Path,month:&str)->SqlResult<Finance> {
    let c=open(path)?;
    let billed:i64=c.query_row("SELECT COALESCE(SUM(total_minor),0) FROM invoices WHERE ?1='' OR substr(issued_on,1,7)=?1",[month],|r|r.get(0))?;
    let received:i64=c.query_row("SELECT COALESCE(SUM(amount_minor),0) FROM payments WHERE ?1='' OR CASE WHEN length(paid_on)=10 THEN substr(paid_on,1,7) ELSE strftime('%Y-%m',paid_on,'localtime') END=?1",[month],|r|r.get(0))?;
    let outstanding:i64=c.query_row("SELECT COALESCE(SUM(i.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0)),0) FROM invoices i WHERE ?1='' OR substr(i.issued_on,1,7)=?1",[month],|r|r.get(0))?;
    let expenses:i64=c.query_row("SELECT COALESCE(SUM(amount_minor),0) FROM expenses WHERE ?1='' OR substr(spent_on,1,7)=?1",[month],|r|r.get(0))?;
    Ok(Finance{billed,received,outstanding,expenses})
}
#[derive(Debug,Clone)]
pub struct StockItem {pub id:i64,pub name:String,pub unit:String,pub threshold:i64,pub balance:i64}
#[derive(Debug,Clone)]
pub struct StockLot {pub id:i64,pub item_id:i64,pub batch:String,pub expiry:String,pub balance:i64,pub expired:bool}
#[derive(Debug,Clone)]
pub struct StockMovement {pub delta:i64,pub reason:String,pub date:String,pub prosthesis:Option<i64>}
pub fn stock_items(path:&Path)->SqlResult<Vec<StockItem>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT i.id,i.name,i.unit,i.threshold,COALESCE(SUM(CASE WHEN l.expiry='' OR l.expiry>=date('now','localtime') THEN l.balance ELSE 0 END),0) FROM stock_items i LEFT JOIN stock_lots l ON l.item_id=i.id GROUP BY i.id ORDER BY i.name")?;
    let rows=s.query_map([],|r|Ok(StockItem{id:r.get(0)?,name:r.get(1)?,unit:r.get(2)?,threshold:r.get(3)?,balance:r.get(4)?}))?;
    let result=rows.collect();result
}
pub fn stock_lots(path:&Path,item:i64)->SqlResult<Vec<StockLot>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT id,item_id,batch,expiry,balance,expiry<>'' AND expiry<date('now','localtime') FROM stock_lots WHERE item_id=?1 ORDER BY expiry='',expiry,id")?;
    let rows=s.query_map([item],|r|Ok(StockLot{id:r.get(0)?,item_id:r.get(1)?,batch:r.get(2)?,expiry:r.get(3)?,balance:r.get(4)?,expired:r.get(5)?}))?;
    let result=rows.collect();result
}
pub fn stock_movements(path:&Path,lot:i64)->SqlResult<Vec<StockMovement>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT delta,reason,datetime(changed_at,'localtime'),prosthesis_id FROM stock_movements WHERE lot_id=?1 ORDER BY id DESC")?;
    let rows=s.query_map([lot],|r|Ok(StockMovement{delta:r.get(0)?,reason:r.get(1)?,date:r.get(2)?,prosthesis:r.get(3)?}))?;
    let result=rows.collect();result
}
pub fn add_stock_item(path:&Path,name:&str,unit:&str,threshold:i64)->SqlResult<()>{
    if name.trim().is_empty() || unit.trim().is_empty() || threshold<0{return Err(rusqlite::Error::InvalidQuery);}
    let c=open(path)?;
    c.execute("INSERT INTO stock_items(name,unit,threshold) VALUES(?1,?2,?3)",params![name.trim(),unit.trim(),threshold])?;
    Ok(())
}
pub fn add_stock_lot(path:&Path,item:i64,batch:&str,expiry:&str)->SqlResult<()>{
    if batch.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
    let c=open(path)?;
    c.execute("INSERT INTO stock_lots(item_id,batch,expiry) VALUES(?1,?2,?3)",params![item,batch.trim(),expiry.trim()])?;
    Ok(())
}
pub fn move_stock(path:&Path,lot:i64,delta:i64,reason:&str,prosthesis:Option<i64>)->SqlResult<()>{
    if delta==0 || reason.trim().is_empty() || (delta>0 && prosthesis.is_some()){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (balance,expired):(i64,bool)=tx.query_row("SELECT balance,expiry<>'' AND expiry<date('now','localtime') FROM stock_lots WHERE id=?1",[lot],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let next=balance.checked_add(delta).filter(|n|*n>=0).ok_or(rusqlite::Error::InvalidQuery)?;
    if prosthesis.is_some() && expired{return Err(rusqlite::Error::InvalidQuery);}
    if let Some(id)=prosthesis {
        let eligible:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM prostheses WHERE id=?1 AND stage NOT IN ('prete','livree'))",[id],|r|r.get(0))?;
        if !eligible{return Err(rusqlite::Error::InvalidQuery);}
    }
    tx.execute("UPDATE stock_lots SET balance=?1 WHERE id=?2",params![next,lot])?;
    tx.execute("INSERT INTO stock_movements(lot_id,delta,reason,prosthesis_id) VALUES(?1,?2,?3,?4)",params![lot,delta,reason.trim(),prosthesis])?;
    tx.commit()
}
#[derive(Debug,Clone)]
pub struct Personnel {pub id:i64,pub name:String,pub specialty:String,pub active:bool}
pub fn load_personnel(path:&Path)->SqlResult<Vec<Personnel>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT id,name,specialty,active FROM personnel ORDER BY active DESC,name,id")?;
    let rows=s.query_map([],|r|Ok(Personnel{id:r.get(0)?,name:r.get(1)?,specialty:r.get(2)?,active:r.get(3)?}))?;
    let result=rows.collect();result
}
pub fn add_personnel(path:&Path,name:&str,specialty:&str)->SqlResult<()> {
    if name.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
    let c=open(path)?;
    c.execute("INSERT INTO personnel(name,specialty) VALUES(?1,?2)",params![name.trim(),specialty.trim()])?;
    Ok(())
}
pub fn set_personnel_active(path:&Path,id:i64,active:bool)->SqlResult<()> {
    let c=open(path)?;
    if c.execute("UPDATE personnel SET active=?1 WHERE id=?2",params![active,id])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    Ok(())
}
pub fn assign_personnel(path:&Path,prosthesis:i64,person:i64)->SqlResult<()> {
    let mut c=open(path)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let name:String=tx.query_row("SELECT name FROM personnel WHERE id=?1 AND active=1",[person],|r|r.get(0))?;
    if tx.execute("UPDATE prostheses SET personnel_id=?1,technician=?2 WHERE id=?3 AND stage NOT IN ('prete','livree')",params![person,name,prosthesis])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    tx.execute("INSERT INTO personnel_assignments(prosthesis_id,personnel_id,assigned_name) VALUES(?1,?2,?3)",params![prosthesis,person,name])?;
    tx.commit()
}
#[derive(Debug,Clone)]
pub struct Assignment {pub name:String,pub date:String}
pub fn load_assignments(path:&Path,prosthesis:i64)->SqlResult<Vec<Assignment>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT assigned_name,datetime(changed_at,'localtime') FROM personnel_assignments WHERE prosthesis_id=?1 ORDER BY id DESC")?;
    let rows=s.query_map([prosthesis],|r|Ok(Assignment{name:r.get(0)?,date:r.get(1)?}))?;
    let result=rows.collect();result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn price_and_teeth_validation() {
        assert_eq!(parse_price("123,45"),Some(12345));
        assert_eq!(parse_price("0.5"),Some(50));
        assert_eq!(parse_price("-1"),None);
        assert_eq!(parse_price("1.234"),None);
        assert!(fdi_valid("11 28 36 48"));
        assert!(!fdi_valid("19"));
        assert!(!fdi_valid("11 11"));
    }
    #[test]
    fn actual_database_workflow() {
        let unique=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path=std::env::temp_dir().join(format!("novalab-test-{}-{unique}.db",std::process::id()));
        initialize(&path).unwrap();
        initialize(&path).unwrap();
        add_dentist(&path,"Dr Exemple").unwrap();
        let dentist=load_dentists(&path).unwrap()[0].id;
        assert!(add_order(&path,"invalid",999999,"","").is_err());
        add_order(&path,"TEST-1",dentist,"2027-01-01","").unwrap();
        let order=load_orders(&path).unwrap()[0].id;
        add_catalogue(&path,"Couronne","Zircone",12000).unwrap();
        assert_eq!(load_catalogue(&path).unwrap()[0].price_minor,12000);
        add_prosthesis(&path,order,"Couronne","Zircone","11","A2","").unwrap();
        let p=load_prostheses(&path,order).unwrap()[0].id;
        add_personnel(&path,"Technicien A","Céramique").unwrap();
        let person=load_personnel(&path).unwrap()[0].id;
        assign_personnel(&path,p,person).unwrap();
        assert_eq!(load_prostheses(&path,order).unwrap()[0].personnel_id,Some(person));
        assert_eq!(load_assignments(&path,p).unwrap().len(),1);
        set_personnel_active(&path,person,false).unwrap();
        assert!(assign_personnel(&path,p,person).is_err());
        assert_eq!(load_prostheses(&path,order).unwrap()[0].technician,"Technicien A");
        advance(&path,p,"reception").unwrap();
        assert!(advance(&path,p,"reception").is_err());
        assert_eq!(load_history(&path,p).unwrap().len(),2);
        revise_due(&path,order,"2000-01-01").unwrap();
        assert!(load_orders(&path).unwrap()[0].overdue);
        for stage in STAGES.iter().skip(1).take(3) {advance(&path,p,stage).unwrap();}
        assert!(advance(&path,p,"finition").is_err());
        assert!(quality_approve(&path,p,"").is_err());
        save_trace(&path,p,"finition","LOT-TEST","Technicien test").unwrap();
        assert_eq!(load_prostheses(&path,order).unwrap()[0].batch,"LOT-TEST");
        rework(&path,p,"finition","fabrication","Retouche test").unwrap();
        assert_eq!(load_history(&path,p).unwrap()[0].reason,"Retouche test");
        advance(&path,p,"fabrication").unwrap();
        advance(&path,p,"essayage").unwrap();
        quality_approve(&path,p,"Contrôle conforme").unwrap();
        assert_eq!(load_orders(&path).unwrap()[0].status,"ready");
        advance(&path,p,"prete").unwrap();
        assert_eq!(load_orders(&path).unwrap()[0].status,"delivered");
        assert!(!load_orders(&path).unwrap()[0].overdue);
        let cat=load_catalogue(&path).unwrap()[0].id;
        save_client_price(&path,dentist,cat,12000).unwrap();
        assert_eq!(client_prices(&path).unwrap()[0].amount,12000);
        add_stock_item(&path,"Zircone","g",2000).unwrap();
        let item=stock_items(&path).unwrap()[0].id;
        add_stock_lot(&path,item,"LOT-01","").unwrap();
        let lot=stock_lots(&path,item).unwrap()[0].id;
        move_stock(&path,lot,5000,"Réception",None).unwrap();
        assert!(move_stock(&path,lot,-6000,"Sortie",None).is_err());
        assert!(move_stock(&path,lot,-1000,"Production",Some(p)).is_err());
        move_stock(&path,lot,-3500,"Sortie",None).unwrap();
        assert_eq!(stock_items(&path).unwrap()[0].balance,1500);
        assert_eq!(stock_movements(&path,lot).unwrap().len(),2);
        add_stock_lot(&path,item,"EXPIRE","2000-01-01").unwrap();
        let expired=stock_lots(&path,item).unwrap().into_iter().find(|l|l.expired).unwrap().id;
        move_stock(&path,expired,10000,"Inventaire",None).unwrap();
        assert_eq!(stock_items(&path).unwrap()[0].balance,1500);
        issue_invoice(&path,order,"FACT-TEST").unwrap();
        save_client_price(&path,dentist,cat,15000).unwrap();
        remove_client_price(&path,dentist,cat).unwrap();
        add_expense(&path,"Matériaux","Test",2000,"2026-01-01").unwrap();
        assert_eq!(load_expenses(&path).unwrap().len(),1);
        assert!(issue_invoice(&path,order,"FACT-2").is_err());
        assert!(add_prosthesis(&path,order,"Couronne","Zircone","12","","").is_err());
        let invoice=load_invoices(&path).unwrap().remove(0);
        assert_eq!(invoice.total,12000);
        assert_eq!(invoice_details(&path,invoice.id).unwrap().len(),1);
        assert!(record_payment(&path,invoice.id,12001,"Espèces","").is_err());
        record_payment(&path,invoice.id,5000,"Espèces","").unwrap();
        assert_eq!(load_invoices(&path).unwrap()[0].paid,5000);
        record_payment(&path,invoice.id,7000,"Virement","TEST").unwrap();
        assert!(record_payment(&path,invoice.id,1,"Espèces","").is_err());
        assert_eq!(load_payments(&path,invoice.id).unwrap().len(),2);
        let f=finance(&path,"").unwrap();
        assert_eq!((f.billed,f.received,f.outstanding,f.expenses),(12000,12000,0,2000));
        set_money_mode(&path,"both").unwrap();
        assert_eq!(get_money_mode(&path).unwrap(),"both");
        assert_eq!(money(1500000,"both"),"15 000,00 DA (1 500 000 centimes)");
        let c=open(&path).unwrap();
        assert_eq!(c.query_row("SELECT COUNT(*) FROM stage_history",[],|r|r.get::<_,i64>(0)).unwrap(),10);
        drop(c);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn schema_and_dentists_work_in_memory() {
        // Use the same SQLite constraints without creating any patient files.
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(
            "PRAGMA foreign_keys=ON;
             CREATE TABLE dentists (id INTEGER PRIMARY KEY, name TEXT NOT NULL CHECK(length(trim(name)) > 0));
             CREATE TABLE orders (id INTEGER PRIMARY KEY, dentist_id INTEGER NOT NULL REFERENCES dentists(id));"
        ).unwrap();
        connection.execute("INSERT INTO dentists(name) VALUES (?1)", ["Dr Exemple"]).unwrap();
        assert_eq!(connection.query_row("SELECT COUNT(*) FROM dentists", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        assert!(connection.execute("INSERT INTO orders(dentist_id) VALUES (999)", []).is_err());
    }
}
