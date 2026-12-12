use rusqlite::{Connection,Result as SqlResult};
use std::path::{Path,PathBuf};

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

pub const SCHEMA_VERSION:i64=65;

fn schema_error(message:String)->rusqlite::Error{
    rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_ERROR),Some(message))
}

pub fn initialize(path: &Path) -> SqlResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|_| rusqlite::Error::InvalidPath(parent.to_path_buf()))?;
    }
    initialize_connection(&mut open(path)?)
}

/// Also used to upgrade a staged backup before replacing the live database.
pub fn initialize_connection(connection:&mut Connection)->SqlResult<()>{
    connection.pragma_update(None, "foreign_keys", "ON")?;
    let tx=connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_version (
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
         UPDATE schema_version SET version=2 WHERE version=1;"
    )?;
    if tx.query_row("SELECT COUNT(*) FROM schema_version",[],|r|r.get::<_,i64>(0))?!=1{
        return Err(schema_error("Version de base incohérente. Conservez les données et contactez le support.".into()));
    }
    let version:i64=tx.query_row("SELECT version FROM schema_version",[],|r|r.get(0))?;
    if version>SCHEMA_VERSION{
        return Err(schema_error(format!("Base créée par une version plus récente (schéma {version}, maximum pris en charge {SCHEMA_VERSION}). Installez une version compatible de Novalab. Ne supprimez pas la base.")));
    }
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
    } else if !(3..=SCHEMA_VERSION).contains(&version) {return Err(schema_error(format!("Version de base non prise en charge : {version}. Conservez les données.")));}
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
    if version<=14{
        tx.execute_batch("ALTER TABLE dentists ADD COLUMN first_name TEXT NOT NULL DEFAULT '';
        ALTER TABLE dentists ADD COLUMN last_name TEXT NOT NULL DEFAULT '';
        ALTER TABLE dentists ADD COLUMN practice TEXT NOT NULL DEFAULT '';
        ALTER TABLE dentists ADD COLUMN email TEXT NOT NULL DEFAULT '';
        ALTER TABLE dentists ADD COLUMN phone TEXT NOT NULL DEFAULT '';
        UPDATE schema_version SET version=15;")?;
    }
    if version<=15{
        tx.execute_batch("ALTER TABLE prostheses ADD COLUMN shade_system TEXT NOT NULL DEFAULT '';
        ALTER TABLE prostheses ADD COLUMN material_brand TEXT NOT NULL DEFAULT '';
        ALTER TABLE prostheses ADD COLUMN manufacturer TEXT NOT NULL DEFAULT '';
        ALTER TABLE prostheses ADD COLUMN translucency TEXT NOT NULL DEFAULT '';
        ALTER TABLE prostheses ADD COLUMN manufacturing_method TEXT NOT NULL DEFAULT '';
        ALTER TABLE prostheses ADD COLUMN instructions TEXT NOT NULL DEFAULT '';
        UPDATE schema_version SET version=16;")?;
    }
    if version<=16{
        tx.execute_batch("CREATE TABLE dental_reference (
            id INTEGER PRIMARY KEY, category TEXT NOT NULL, label TEXT NOT NULL COLLATE NOCASE,
            active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)), UNIQUE(category,label)
        ); UPDATE schema_version SET version=17;")?;
        for (category,labels) in [("Type de restauration",crate::dental_catalogue::TYPES),("Matériau",crate::dental_catalogue::MATERIALS),("Translucidité",crate::dental_catalogue::TRANSLUCENCY),("Méthode",crate::dental_catalogue::METHODS)]{
            for label in labels{tx.execute("INSERT INTO dental_reference(category,label) VALUES(?1,?2)",rusqlite::params![category,label])?;}
        }
    }
    if version<=17{
        tx.execute_batch("CREATE TABLE prescription_units (
            prosthesis_id INTEGER NOT NULL REFERENCES prostheses(id) ON DELETE CASCADE,
            tooth INTEGER NOT NULL CHECK(tooth BETWEEN 11 AND 48 AND tooth%10 BETWEEN 1 AND 8),
            role TEXT NOT NULL, shade TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '',
            PRIMARY KEY(prosthesis_id,tooth)
        ); UPDATE schema_version SET version=18;")?;
    }
    if version<=18{
        tx.execute_batch("CREATE TABLE workflow_templates(kind TEXT PRIMARY KEY,steps TEXT NOT NULL);
        CREATE TABLE prosthesis_workflows(prosthesis_id INTEGER PRIMARY KEY REFERENCES prostheses(id) ON DELETE CASCADE,steps TEXT NOT NULL);
        UPDATE schema_version SET version=19;")?;
    }
    if version<=19{
        tx.execute_batch("ALTER TABLE dentists ADD COLUMN active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1));
        CREATE TRIGGER active_dentist_new_order BEFORE INSERT ON orders WHEN EXISTS(SELECT 1 FROM dentists WHERE id=NEW.dentist_id AND active=0) BEGIN SELECT RAISE(ABORT,'Dentiste archive'); END;
        UPDATE schema_version SET version=20;")?;
    }
    if version<=20{
        tx.execute_batch("ALTER TABLE orders ADD COLUMN patient_ref TEXT NOT NULL DEFAULT '';
        ALTER TABLE prostheses ADD COLUMN agreed_price_minor INTEGER CHECK(agreed_price_minor>=0);
        UPDATE schema_version SET version=21;")?;
    }
    if version<=21{tx.execute_batch("ALTER TABLE orders ADD COLUMN cancelled INTEGER NOT NULL DEFAULT 0 CHECK(cancelled IN (0,1));
CREATE TRIGGER cancelled_order_update BEFORE UPDATE ON orders WHEN OLD.cancelled=1 AND NEW.cancelled=1 BEGIN SELECT RAISE(ABORT,'Commande annulée'); END;
CREATE TRIGGER cancelled_order_delete BEFORE DELETE ON orders WHEN OLD.cancelled=1 BEGIN SELECT RAISE(ABORT,'Commande annulée'); END;
CREATE TRIGGER cancelled_prostheses_insert BEFORE INSERT ON prostheses WHEN EXISTS(SELECT 1 FROM orders WHERE id=NEW.order_id AND cancelled=1) BEGIN SELECT RAISE(ABORT,'Commande annulée'); END;
CREATE TRIGGER cancelled_prostheses_update BEFORE UPDATE ON prostheses WHEN EXISTS(SELECT 1 FROM orders WHERE id IN (OLD.order_id,NEW.order_id) AND cancelled=1) BEGIN SELECT RAISE(ABORT,'Commande annulée'); END;
CREATE TRIGGER cancelled_prostheses_delete BEFORE DELETE ON prostheses WHEN EXISTS(SELECT 1 FROM orders WHERE id=OLD.order_id AND cancelled=1) BEGIN SELECT RAISE(ABORT,'Commande annulée'); END;
CREATE TRIGGER cancelled_invoices_insert BEFORE INSERT ON invoices WHEN EXISTS(SELECT 1 FROM orders WHERE id=NEW.order_id AND cancelled=1) BEGIN SELECT RAISE(ABORT,'Commande annulée'); END;
CREATE TRIGGER cancelled_stock_movements_insert BEFORE INSERT ON stock_movements WHEN EXISTS(SELECT 1 FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=NEW.prosthesis_id AND o.cancelled=1) BEGIN SELECT RAISE(ABORT,'Commande annulée'); END;
CREATE TRIGGER cancelled_personnel_assignments_insert BEFORE INSERT ON personnel_assignments WHEN EXISTS(SELECT 1 FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=NEW.prosthesis_id AND o.cancelled=1) BEGIN SELECT RAISE(ABORT,'Commande annulée'); END;
CREATE TRIGGER cancelled_trace_history_insert BEFORE INSERT ON trace_history WHEN EXISTS(SELECT 1 FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=NEW.prosthesis_id AND o.cancelled=1) BEGIN SELECT RAISE(ABORT,'Commande annulée'); END;
CREATE TRIGGER cancelled_stage_history_insert BEFORE INSERT ON stage_history WHEN EXISTS(SELECT 1 FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=NEW.prosthesis_id AND o.cancelled=1) BEGIN SELECT RAISE(ABORT,'Commande annulée'); END;
CREATE TRIGGER cancelled_prescription_units_insert BEFORE INSERT ON prescription_units WHEN EXISTS(SELECT 1 FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=NEW.prosthesis_id AND o.cancelled=1) BEGIN SELECT RAISE(ABORT,'Commande annulée'); END;
CREATE TRIGGER cancelled_prosthesis_workflows_insert BEFORE INSERT ON prosthesis_workflows WHEN EXISTS(SELECT 1 FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=NEW.prosthesis_id AND o.cancelled=1) BEGIN SELECT RAISE(ABORT,'Commande annulée'); END;
UPDATE schema_version SET version=22;")?;}
    if version<=22{
        tx.execute_batch("ALTER TABLE catalogue ADD COLUMN per_element INTEGER NOT NULL DEFAULT 0 CHECK(per_element IN (0,1));
        ALTER TABLE catalogue ADD COLUMN material_cost_minor INTEGER CHECK(material_cost_minor>=0);
        ALTER TABLE catalogue ADD COLUMN labour_cost_minor INTEGER CHECK(labour_cost_minor>=0);
        ALTER TABLE catalogue ADD COLUMN fixed_cost_minor INTEGER CHECK(fixed_cost_minor>=0);
        ALTER TABLE prostheses ADD COLUMN estimated_cost_minor INTEGER CHECK(estimated_cost_minor>=0);
        UPDATE schema_version SET version=23;")?;
    }
    if version<=23{
        // Keep the original invoice header and payment IDs. The first order is
        // the compatibility anchor; invoice_orders is the authoritative membership.
        tx.execute_batch("CREATE TABLE invoice_orders (
            invoice_id INTEGER NOT NULL REFERENCES invoices(id),
            order_id INTEGER NOT NULL UNIQUE REFERENCES orders(id),
            PRIMARY KEY(invoice_id,order_id)
        );
        INSERT INTO invoice_orders(invoice_id,order_id) SELECT id,order_id FROM invoices;
        CREATE TRIGGER invoice_order_guard BEFORE INSERT ON invoice_orders
        WHEN NOT EXISTS(SELECT 1 FROM invoices i JOIN orders anchor ON anchor.id=i.order_id JOIN orders member ON member.id=NEW.order_id WHERE i.id=NEW.invoice_id AND anchor.dentist_id=member.dentist_id AND member.cancelled=0)
        BEGIN SELECT RAISE(ABORT,'Commande incompatible avec la facture'); END;
        CREATE TRIGGER invoice_anchor_membership AFTER INSERT ON invoices
        BEGIN INSERT INTO invoice_orders(invoice_id,order_id) VALUES(NEW.id,NEW.order_id); END;
        CREATE TRIGGER invoice_membership_immutable_update BEFORE UPDATE ON invoice_orders
        BEGIN SELECT RAISE(ABORT,'Affectation facture immuable'); END;
        CREATE TRIGGER invoice_membership_immutable_delete BEFORE DELETE ON invoice_orders
        BEGIN SELECT RAISE(ABORT,'Affectation facture immuable'); END;
        CREATE TRIGGER invoice_line_membership BEFORE INSERT ON invoice_lines
        WHEN NOT EXISTS(SELECT 1 FROM prostheses p JOIN invoice_orders io ON io.order_id=p.order_id WHERE p.id=NEW.prosthesis_id AND io.invoice_id=NEW.invoice_id)
        BEGIN SELECT RAISE(ABORT,'Prothèse hors facture'); END;
        UPDATE schema_version SET version=24;")?;
    }
    if version<=24{
        tx.execute_batch("ALTER TABLE stock_lots ADD COLUMN unit_cost_minor INTEGER CHECK(unit_cost_minor>=0);
        ALTER TABLE stock_movements ADD COLUMN consumption_cost_minor INTEGER CHECK(consumption_cost_minor>=0);
        CREATE TABLE production_cost_entries(
            id INTEGER PRIMARY KEY,
            prosthesis_id INTEGER NOT NULL REFERENCES prostheses(id),
            category TEXT NOT NULL CHECK(category IN ('labour','other')),
            description TEXT NOT NULL,
            minutes INTEGER CHECK(minutes>0),
            hourly_rate_minor INTEGER CHECK(hourly_rate_minor>=0),
            amount_minor INTEGER NOT NULL CHECK(amount_minor>=0),
            actor TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            voided INTEGER NOT NULL DEFAULT 0 CHECK(voided IN (0,1))
        );
        CREATE INDEX production_cost_by_prosthesis ON production_cost_entries(prosthesis_id);
        CREATE TABLE production_cost_review(
            prosthesis_id INTEGER PRIMARY KEY REFERENCES prostheses(id),
            actor TEXT NOT NULL,
            reviewed_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        UPDATE schema_version SET version=25;")?;
    }
    if version<=25{
        tx.execute_batch("CREATE TABLE tariff_history(
            id INTEGER PRIMARY KEY,
            catalogue_id INTEGER NOT NULL,
            dentist_id INTEGER,
            service TEXT NOT NULL,
            client TEXT,
            old_price INTEGER,
            new_price INTEGER,
            old_unit INTEGER,
            new_unit INTEGER,
            actor TEXT NOT NULL DEFAULT '',
            reason TEXT NOT NULL DEFAULT '',
            changed_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE INDEX tariff_history_lookup ON tariff_history(catalogue_id,dentist_id,id);
        INSERT INTO tariff_history(catalogue_id,service,new_price,new_unit,reason)
          SELECT id,kind||' / '||material,price_minor,per_element,'Tarif initial constaté' FROM catalogue;
        INSERT INTO tariff_history(catalogue_id,dentist_id,service,client,new_price,new_unit,reason)
          SELECT c.id,d.id,c.kind||' / '||c.material,d.name,p.price_minor,c.per_element,'Tarif initial constaté'
          FROM client_prices p JOIN catalogue c ON c.id=p.catalogue_id JOIN dentists d ON d.id=p.dentist_id;
        CREATE TRIGGER tariff_history_no_update BEFORE UPDATE ON tariff_history BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        CREATE TRIGGER tariff_history_no_delete BEFORE DELETE ON tariff_history BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        UPDATE schema_version SET version=26;")?;
    }
    if version<=26{
        tx.execute_batch("ALTER TABLE invoices ADD COLUMN discount_minor INTEGER NOT NULL DEFAULT 0 CHECK(discount_minor>=0);
        CREATE TABLE customer_receipts(id INTEGER PRIMARY KEY,dentist_id INTEGER NOT NULL REFERENCES dentists(id),amount_minor INTEGER NOT NULL CHECK(amount_minor>0),method TEXT NOT NULL,reference TEXT NOT NULL,actor TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT (datetime('now')));
        ALTER TABLE payments ADD COLUMN receipt_id INTEGER REFERENCES customer_receipts(id);
        UPDATE schema_version SET version=27;")?;
    }
    if version<=27{
        tx.execute_batch("ALTER TABLE invoices ADD COLUMN prior_balance_minor INTEGER;
        ALTER TABLE invoices ADD COLUMN issuer_name TEXT NOT NULL DEFAULT '';
        ALTER TABLE invoices ADD COLUMN issuer_address TEXT NOT NULL DEFAULT '';
        ALTER TABLE invoices ADD COLUMN issuer_contact TEXT NOT NULL DEFAULT '';
        ALTER TABLE invoices ADD COLUMN issuer_legal TEXT NOT NULL DEFAULT '';
        ALTER TABLE invoices ADD COLUMN client_practice TEXT NOT NULL DEFAULT '';
        ALTER TABLE invoices ADD COLUMN client_contact TEXT NOT NULL DEFAULT '';
        ALTER TABLE invoice_lines ADD COLUMN gross_minor INTEGER CHECK(gross_minor>=0);
        ALTER TABLE invoice_lines ADD COLUMN fdi TEXT NOT NULL DEFAULT '';
        ALTER TABLE invoice_lines ADD COLUMN quantity INTEGER CHECK(quantity>0);
        ALTER TABLE invoice_lines ADD COLUMN unit_price_minor INTEGER CHECK(unit_price_minor>=0);
        UPDATE invoice_lines SET gross_minor=amount_minor WHERE invoice_id IN (SELECT id FROM invoices WHERE discount_minor=0);
        UPDATE schema_version SET version=28;")?;
    }
    if version<=28{
        tx.execute_batch("ALTER TABLE prostheses ADD COLUMN agreed_quantity INTEGER CHECK(agreed_quantity>0);
        ALTER TABLE prostheses ADD COLUMN agreed_unit_price_minor INTEGER CHECK(agreed_unit_price_minor>=0);
        UPDATE schema_version SET version=29;")?;
    }
    if version<=29{
        tx.execute_batch("ALTER TABLE accounts ADD COLUMN personnel_id INTEGER REFERENCES personnel(id);
        CREATE UNIQUE INDEX account_personnel_unique ON accounts(personnel_id) WHERE personnel_id IS NOT NULL;
        UPDATE schema_version SET version=30;")?;
    }
    if version<=30{
        tx.execute_batch("ALTER TABLE dentists ADD COLUMN title TEXT NOT NULL DEFAULT '' CHECK(title IN ('','Dr','Pr'));
        UPDATE schema_version SET version=31;")?;
    }
    if version<=31{
        tx.execute_batch("ALTER TABLE dentists RENAME COLUMN title TO old_title;
        ALTER TABLE dentists ADD COLUMN title TEXT NOT NULL DEFAULT '' CHECK(title IN ('','Dr','Pr','M.','Mme'));
        UPDATE dentists SET title=old_title;
        ALTER TABLE dentists DROP COLUMN old_title;
        UPDATE schema_version SET version=32;")?;
    }
    if version<=32{
        tx.execute_batch("ALTER TABLE accounts ADD COLUMN profile_email TEXT NOT NULL DEFAULT '';
        ALTER TABLE accounts ADD COLUMN profile_phone TEXT NOT NULL DEFAULT '';
        UPDATE schema_version SET version=33;")?;
    }
    if version<=33{
        tx.execute_batch("ALTER TABLE accounts ADD COLUMN profile_photo BLOB CHECK(profile_photo IS NULL OR length(profile_photo)=65536);
        CREATE TABLE identity_requests(
            id INTEGER PRIMARY KEY,account_id INTEGER NOT NULL REFERENCES accounts(id),
            personnel_id INTEGER NOT NULL REFERENCES personnel(id),old_name TEXT NOT NULL,old_function TEXT NOT NULL,
            new_name TEXT,new_function TEXT,status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','approved','rejected')),
            created_at TEXT NOT NULL DEFAULT (datetime('now')),decided_by INTEGER REFERENCES accounts(id),
            decided_at TEXT,decision_note TEXT NOT NULL DEFAULT '',CHECK(new_name IS NOT NULL OR new_function IS NOT NULL)
        );
        CREATE UNIQUE INDEX identity_one_pending ON identity_requests(account_id) WHERE status='pending';
        CREATE TABLE notifications(
            id INTEGER PRIMARY KEY,account_id INTEGER NOT NULL REFERENCES accounts(id),title TEXT NOT NULL,body TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),read_at TEXT
        );
        CREATE INDEX notifications_recipient ON notifications(account_id,read_at,id);
        UPDATE schema_version SET version=34;")?;
    }
    if version<=34{
        tx.execute_batch("CREATE TABLE stock_barcodes(
            code TEXT PRIMARY KEY NOT NULL CHECK(length(code) BETWEEN 1 AND 128),
            item_id INTEGER NOT NULL REFERENCES stock_items(id),
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE INDEX stock_barcode_item ON stock_barcodes(item_id);
        UPDATE schema_version SET version=35;")?;
    }
    if version<=35{
        tx.execute_batch("ALTER TABLE stock_items ADD COLUMN manufacturer TEXT NOT NULL DEFAULT '';
        ALTER TABLE stock_barcodes ADD COLUMN package_quantity INTEGER CHECK(package_quantity>0);
        CREATE TABLE stock_suppliers(id INTEGER PRIMARY KEY,name TEXT NOT NULL COLLATE NOCASE UNIQUE);
        CREATE TABLE stock_receipts(
            id INTEGER PRIMARY KEY,movement_id INTEGER NOT NULL UNIQUE REFERENCES stock_movements(id),
            supplier_id INTEGER REFERENCES stock_suppliers(id),supplier_name TEXT NOT NULL DEFAULT '',
            manufacturer TEXT NOT NULL DEFAULT '',barcode TEXT NOT NULL,
            package_quantity INTEGER CHECK(package_quantity>0),package_count INTEGER CHECK(package_count>0),
            purchase_total_minor INTEGER CHECK(purchase_total_minor>=0),
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            CHECK((package_quantity IS NULL)=(package_count IS NULL))
        );
        UPDATE schema_version SET version=36;")?;
    }
    if version<=36{
        tx.execute_batch("ALTER TABLE notifications ADD COLUMN stock_item_id INTEGER REFERENCES stock_items(id);
        ALTER TABLE notifications ADD COLUMN stock_lot_id INTEGER REFERENCES stock_lots(id);
        CREATE TABLE stock_alert_state(
            account_id INTEGER NOT NULL REFERENCES accounts(id),
            alert_key TEXT NOT NULL, severity INTEGER NOT NULL CHECK(severity IN (1,2)),
            notification_id INTEGER NOT NULL REFERENCES notifications(id),
            PRIMARY KEY(account_id,alert_key)
        );
        UPDATE schema_version SET version=37;")?;
    }
    if version<=37{
        tx.execute_batch("CREATE TABLE material_cost_resolutions(
            movement_id INTEGER PRIMARY KEY REFERENCES stock_movements(id),
            amount_minor INTEGER NOT NULL CHECK(amount_minor>=0),
            reason TEXT NOT NULL CHECK(length(trim(reason))>0),
            actor TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT(datetime('now'))
        );
        CREATE INDEX IF NOT EXISTS stock_movement_prosthesis ON stock_movements(prosthesis_id);
        CREATE TRIGGER material_resolution_no_update BEFORE UPDATE ON material_cost_resolutions BEGIN SELECT RAISE(ABORT,'Justificatif immuable'); END;
        CREATE TRIGGER material_resolution_no_delete BEFORE DELETE ON material_cost_resolutions BEGIN SELECT RAISE(ABORT,'Justificatif immuable'); END;
        UPDATE schema_version SET version=38;")?;
    }
    if version<=38{
        tx.execute_batch("CREATE TABLE catalogue_rules(
            id INTEGER PRIMARY KEY,
            catalogue_id INTEGER NOT NULL REFERENCES catalogue(id),
            min_teeth INTEGER NOT NULL CHECK(min_teeth BETWEEN 1 AND 32),
            max_teeth INTEGER NOT NULL CHECK(max_teeth BETWEEN min_teeth AND 32),
            sides TEXT NOT NULL CHECK(sides IN ('any','unilateral','bilateral')),
            groups TEXT NOT NULL CHECK(groups IN ('any','contiguous','separate')),
            price_minor INTEGER NOT NULL CHECK(price_minor>=0)
        );
        CREATE INDEX catalogue_rules_item ON catalogue_rules(catalogue_id);
        CREATE TABLE catalogue_rule_history(
            id INTEGER PRIMARY KEY,catalogue_id INTEGER NOT NULL REFERENCES catalogue(id),
            previous_rules TEXT NOT NULL,new_rules TEXT NOT NULL,actor TEXT NOT NULL,reason TEXT NOT NULL,
            changed_at TEXT NOT NULL DEFAULT(datetime('now'))
        );
        CREATE TRIGGER catalogue_rule_history_no_update BEFORE UPDATE ON catalogue_rule_history BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        CREATE TRIGGER catalogue_rule_history_no_delete BEFORE DELETE ON catalogue_rule_history BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        UPDATE schema_version SET version=39;")?;
    }
    if version<=39{
        tx.execute_batch("ALTER TABLE customer_receipts ADD COLUMN advance_minor INTEGER NOT NULL DEFAULT 0 CHECK(advance_minor>=0 AND advance_minor<=amount_minor);
        CREATE INDEX IF NOT EXISTS customer_receipts_dentist ON customer_receipts(dentist_id);
        UPDATE schema_version SET version=40;")?;
    }
    if version<=40{
        tx.execute_batch("CREATE TABLE advance_allocations(
            id INTEGER PRIMARY KEY,
            receipt_id INTEGER NOT NULL REFERENCES customer_receipts(id),
            payment_id INTEGER NOT NULL UNIQUE REFERENCES payments(id),
            amount_minor INTEGER NOT NULL CHECK(amount_minor>0),
            actor TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT(datetime('now'))
        );
        CREATE INDEX advance_allocations_receipt ON advance_allocations(receipt_id);
        CREATE TRIGGER advance_allocation_guard BEFORE INSERT ON advance_allocations BEGIN
          SELECT CASE WHEN NOT EXISTS(
            SELECT 1 FROM customer_receipts cr JOIN payments p ON p.id=NEW.payment_id
            JOIN invoices i ON i.id=p.invoice_id JOIN orders o ON o.id=i.order_id
            WHERE cr.id=NEW.receipt_id AND cr.dentist_id=o.dentist_id
              AND p.receipt_id=cr.id AND p.amount_minor=NEW.amount_minor AND p.method='Avance client'
              AND NEW.amount_minor<=cr.advance_minor-COALESCE((SELECT SUM(a.amount_minor) FROM advance_allocations a WHERE a.receipt_id=cr.id),0)
          ) THEN RAISE(ABORT,'Affectation avance invalide') END;
        END;
        CREATE TRIGGER advance_allocations_no_update BEFORE UPDATE ON advance_allocations BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        CREATE TRIGGER advance_allocations_no_delete BEFORE DELETE ON advance_allocations BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        UPDATE schema_version SET version=41;")?;
    }
    if version<=41{
        tx.execute_batch("CREATE TABLE advance_refunds(
            id INTEGER PRIMARY KEY,dentist_id INTEGER NOT NULL REFERENCES dentists(id),
            amount_minor INTEGER NOT NULL CHECK(amount_minor>0),method TEXT NOT NULL CHECK(method IN ('Espèces','Virement')),
            reference TEXT NOT NULL,reason TEXT NOT NULL,actor TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT(datetime('now'))
        );
        CREATE TABLE advance_refund_sources(
            refund_id INTEGER NOT NULL REFERENCES advance_refunds(id),receipt_id INTEGER NOT NULL REFERENCES customer_receipts(id),
            amount_minor INTEGER NOT NULL CHECK(amount_minor>0),PRIMARY KEY(refund_id,receipt_id)
        );
        CREATE INDEX advance_refund_receipt ON advance_refund_sources(receipt_id);
        CREATE VIEW available_advances AS SELECT cr.id,cr.dentist_id,cr.created_at,
          cr.advance_minor-COALESCE((SELECT SUM(a.amount_minor) FROM advance_allocations a WHERE a.receipt_id=cr.id),0)
          -COALESCE((SELECT SUM(s.amount_minor) FROM advance_refund_sources s WHERE s.receipt_id=cr.id),0) AS available FROM customer_receipts cr;
        CREATE TRIGGER advance_refund_guard BEFORE INSERT ON advance_refund_sources BEGIN
          SELECT CASE WHEN NOT EXISTS(SELECT 1 FROM available_advances a JOIN advance_refunds r ON r.id=NEW.refund_id
          WHERE a.id=NEW.receipt_id AND a.dentist_id=r.dentist_id AND NEW.amount_minor<=a.available
          AND NEW.amount_minor<=r.amount_minor-COALESCE((SELECT SUM(s.amount_minor) FROM advance_refund_sources s WHERE s.refund_id=r.id),0))
          THEN RAISE(ABORT,'Remboursement avance invalide') END;
        END;
        CREATE TRIGGER advance_allocation_refund_guard BEFORE INSERT ON advance_allocations BEGIN
          SELECT CASE WHEN NOT EXISTS(SELECT 1 FROM available_advances a WHERE a.id=NEW.receipt_id AND NEW.amount_minor<=a.available)
          THEN RAISE(ABORT,'Avance insuffisante') END;
        END;
        CREATE TRIGGER advance_refunds_no_update BEFORE UPDATE ON advance_refunds BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        CREATE TRIGGER advance_refunds_no_delete BEFORE DELETE ON advance_refunds BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        CREATE TRIGGER advance_refund_sources_no_update BEFORE UPDATE ON advance_refund_sources BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        CREATE TRIGGER advance_refund_sources_no_delete BEFORE DELETE ON advance_refund_sources BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        UPDATE schema_version SET version=42;")?;
    }
    if version<=42{
        tx.execute_batch("ALTER TABLE customer_receipts ADD COLUMN transaction_date TEXT;
        ALTER TABLE advance_refunds ADD COLUMN transaction_date TEXT;
        CREATE TABLE payment_evidence(
            id INTEGER PRIMARY KEY,
            receipt_id INTEGER UNIQUE REFERENCES customer_receipts(id),
            refund_id INTEGER UNIQUE REFERENCES advance_refunds(id),
            filename TEXT NOT NULL,media_type TEXT NOT NULL CHECK(media_type IN ('application/pdf','image/jpeg','image/png')),
            content BLOB NOT NULL CHECK(length(content)>0 AND length(content)<=8388608),
            CHECK((receipt_id IS NULL)<>(refund_id IS NULL))
        );
        CREATE INDEX receipt_external_id ON customer_receipts(method,reference);
        CREATE INDEX refund_external_id ON advance_refunds(method,reference);
        CREATE TRIGGER payment_evidence_no_update BEFORE UPDATE ON payment_evidence BEGIN SELECT RAISE(ABORT,'Justificatif immuable'); END;
        CREATE TRIGGER payment_evidence_no_delete BEFORE DELETE ON payment_evidence BEGIN SELECT RAISE(ABORT,'Justificatif immuable'); END;
        UPDATE schema_version SET version=43;")?;
    }
    if version<=43{
        tx.execute_batch("CREATE TABLE cheques(
            id INTEGER PRIMARY KEY,dentist_id INTEGER NOT NULL REFERENCES dentists(id),
            amount_minor INTEGER NOT NULL CHECK(amount_minor>0),institution TEXT NOT NULL,number TEXT NOT NULL,series TEXT NOT NULL,
            holder TEXT NOT NULL,issued_on TEXT NOT NULL,received_on TEXT NOT NULL,actor TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT(datetime('now')),
            evidence_filename TEXT,evidence_media TEXT,evidence_content BLOB,
            UNIQUE(dentist_id,institution,number,series),
            CHECK(evidence_content IS NULL OR length(evidence_content) BETWEEN 1 AND 8388608)
        );
        CREATE TABLE cheque_events(
            id INTEGER PRIMARY KEY,cheque_id INTEGER NOT NULL REFERENCES cheques(id),
            state TEXT NOT NULL CHECK(state IN ('received','deposited','cleared','rejected')),
            event_date TEXT NOT NULL,reason TEXT NOT NULL,actor TEXT NOT NULL,
            receipt_id INTEGER UNIQUE REFERENCES customer_receipts(id),
            created_at TEXT NOT NULL DEFAULT(datetime('now')),
            CHECK((state='cleared')=(receipt_id IS NOT NULL)),
            CHECK(state<>'rejected' OR length(trim(reason))>0)
        );
        CREATE INDEX cheque_events_lookup ON cheque_events(cheque_id,id);
        CREATE VIEW cheque_current AS SELECT q.*,e.state,e.event_date,e.reason,e.receipt_id FROM cheques q JOIN cheque_events e ON e.id=(SELECT MAX(id) FROM cheque_events WHERE cheque_id=q.id);
        CREATE TRIGGER cheque_event_guard BEFORE INSERT ON cheque_events BEGIN
          SELECT CASE WHEN NOT (
            (NEW.state='received' AND NOT EXISTS(SELECT 1 FROM cheque_events WHERE cheque_id=NEW.cheque_id))
            OR (NEW.state='deposited' AND EXISTS(SELECT 1 FROM cheque_current WHERE id=NEW.cheque_id AND state='received' AND event_date<=NEW.event_date))
            OR (NEW.state IN ('cleared','rejected') AND EXISTS(SELECT 1 FROM cheque_current WHERE id=NEW.cheque_id AND state='deposited' AND event_date<=NEW.event_date))
          ) THEN RAISE(ABORT,'Transition chèque invalide') END;
          SELECT CASE WHEN NEW.state='cleared' AND NOT EXISTS(SELECT 1 FROM cheques q JOIN customer_receipts r ON r.id=NEW.receipt_id WHERE q.id=NEW.cheque_id AND r.dentist_id=q.dentist_id AND r.amount_minor=q.amount_minor AND r.method='Chèque') THEN RAISE(ABORT,'Encaissement chèque invalide') END;
        END;
        CREATE TRIGGER cheques_no_update BEFORE UPDATE ON cheques BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        CREATE TRIGGER cheques_no_delete BEFORE DELETE ON cheques BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        CREATE TRIGGER cheque_events_no_update BEFORE UPDATE ON cheque_events BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        CREATE TRIGGER cheque_events_no_delete BEFORE DELETE ON cheque_events BEGIN SELECT RAISE(ABORT,'Historique immuable'); END;
        UPDATE schema_version SET version=44;")?;
    }
    if version<=44 {
        super::product_identity::migrate(&tx)?;
        tx.execute("UPDATE schema_version SET version=45", [])?;
    }
    if version<=45 {super::material_plan::migrate(&tx)?;tx.execute("UPDATE schema_version SET version=46",[])?;}
    if version<=46 {super::material_plan::migrate_snapshots(&tx)?;tx.execute("UPDATE schema_version SET version=47",[])?;}
    if version<=47 {super::resource_cost::migrate(&tx)?;tx.execute("UPDATE schema_version SET version=48",[])?;}
    if version<=48{
        crate::profiles::migrate_request_notices(&tx)?;
        tx.execute("UPDATE schema_version SET version=49",[])?;
    }
    if version<=49 {super::production_plan::migrate(&tx)?;tx.execute("UPDATE schema_version SET version=50",[])?;}
    if version<=50 {super::production_plan::migrate_actual_overhead(&tx)?;tx.execute("UPDATE schema_version SET version=51",[])?;}
    if version<=51 {super::digital_assets::migrate(&tx)?;tx.execute("UPDATE schema_version SET version=52",[])?;}
    // Retire the experimental order-draft table; registered orders are unaffected.
    if version<=53 {tx.execute_batch("DROP TABLE IF EXISTS order_drafts; UPDATE schema_version SET version=54;")?;}
    if version<=54 {super::digital_assets::migrate_revisions(&tx)?;tx.execute("UPDATE schema_version SET version=55",[])?;}
    if version<=55 {super::product_identity::migrate_cad_mapping(&tx)?;tx.execute("UPDATE schema_version SET version=56",[])?;}
    if version<=56 {super::material_plan::migrate_cad_provenance(&tx)?;tx.execute("UPDATE schema_version SET version=57",[])?;}
    if version <= 57 {
        tx.execute_batch("ALTER TABLE prostheses ADD COLUMN product_line TEXT NOT NULL DEFAULT '';
            ALTER TABLE prostheses ADD COLUMN product_series TEXT NOT NULL DEFAULT '';
            ALTER TABLE prostheses ADD COLUMN material_structure TEXT NOT NULL DEFAULT '';
            UPDATE schema_version SET version=58;")?;
    }
    if version <= 58 {
        super::patients::migrate(&tx)?;
        tx.execute("UPDATE schema_version SET version=59", [])?;
    }
    if version <= 59 {
        tx.execute_batch("ALTER TABLE stock_suppliers ADD COLUMN contact_name TEXT NOT NULL DEFAULT '';
            ALTER TABLE stock_suppliers ADD COLUMN phone TEXT NOT NULL DEFAULT '';
            ALTER TABLE stock_suppliers ADD COLUMN email TEXT NOT NULL DEFAULT '';
            ALTER TABLE stock_suppliers ADD COLUMN address TEXT NOT NULL DEFAULT '';
            ALTER TABLE stock_suppliers ADD COLUMN registration_reference TEXT NOT NULL DEFAULT '';
            ALTER TABLE stock_suppliers ADD COLUMN notes TEXT NOT NULL DEFAULT '';
            UPDATE schema_version SET version=60;")?;
    }
    if version <= 60 {
        tx.execute_batch("CREATE TABLE stock_counts(
                id INTEGER PRIMARY KEY, status TEXT NOT NULL DEFAULT 'open' CHECK(status IN ('open','posted','cancelled')),
                reason TEXT NOT NULL DEFAULT '', started_by INTEGER NOT NULL REFERENCES accounts(id),
                confirmed_by INTEGER REFERENCES accounts(id), started_at TEXT NOT NULL DEFAULT(datetime('now')),
                closed_at TEXT
            );
            CREATE UNIQUE INDEX stock_counts_one_open ON stock_counts(status) WHERE status='open';
            CREATE TABLE stock_count_lines(
                id INTEGER PRIMARY KEY, count_id INTEGER NOT NULL REFERENCES stock_counts(id) ON DELETE CASCADE,
                lot_id INTEGER NOT NULL REFERENCES stock_lots(id), expected_balance INTEGER NOT NULL CHECK(expected_balance>=0),
                counted_balance INTEGER CHECK(counted_balance>=0), UNIQUE(count_id,lot_id)
            );
            CREATE INDEX stock_count_lines_session ON stock_count_lines(count_id,id);
            UPDATE schema_version SET version=61;")?;
    }
    if version <= 61 {
        tx.execute_batch("ALTER TABLE stock_receipts ADD COLUMN delivery_reference TEXT NOT NULL DEFAULT '';
            ALTER TABLE stock_receipts ADD COLUMN supplier_invoice_reference TEXT NOT NULL DEFAULT '';
            ALTER TABLE stock_receipts ADD COLUMN received_on TEXT NOT NULL DEFAULT '';
            UPDATE schema_version SET version=62;")?;
    }
    if version <= 62 {
        tx.execute_batch("CREATE TABLE supplier_obligations(
            id INTEGER PRIMARY KEY,
            supplier_id INTEGER NOT NULL REFERENCES stock_suppliers(id) ON DELETE RESTRICT,
            document_reference TEXT NOT NULL,
            issued_on TEXT NOT NULL,
            due_on TEXT NOT NULL DEFAULT '',
            total_minor INTEGER NOT NULL CHECK(total_minor>0),
            note TEXT NOT NULL DEFAULT '',
            created_by TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            voided_at TEXT,
            voided_by TEXT,
            void_reason TEXT NOT NULL DEFAULT ''
        );
        CREATE TABLE supplier_settlements(
            id INTEGER PRIMARY KEY,
            obligation_id INTEGER NOT NULL REFERENCES supplier_obligations(id) ON DELETE RESTRICT,
            amount_minor INTEGER NOT NULL CHECK(amount_minor>0),
            paid_on TEXT NOT NULL,
            method TEXT NOT NULL,
            reference TEXT NOT NULL DEFAULT '',
            created_by TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            voided_at TEXT,
            voided_by TEXT,
            void_reason TEXT NOT NULL DEFAULT ''
        );
        CREATE INDEX supplier_obligations_due ON supplier_obligations(due_on,id);
        CREATE UNIQUE INDEX supplier_obligation_reference_active ON supplier_obligations(supplier_id,document_reference COLLATE NOCASE) WHERE voided_at IS NULL;
        CREATE INDEX supplier_settlements_obligation ON supplier_settlements(obligation_id,id);
        UPDATE schema_version SET version=63;")?;
    }
    if version<=63 {
        tx.execute_batch("CREATE TABLE preparation_records(
            id INTEGER PRIMARY KEY,
            kind TEXT NOT NULL CHECK(kind IN ('contract','month','issuer','customer','rule')),
            subject INTEGER NOT NULL CHECK(subject>=0),period TEXT NOT NULL,rule_key TEXT NOT NULL,
            previous_id INTEGER UNIQUE REFERENCES preparation_records(id),
            actor_id INTEGER NOT NULL REFERENCES accounts(id),
            created_at TEXT NOT NULL DEFAULT(datetime('now')),content TEXT NOT NULL);
            CREATE INDEX preparation_history ON preparation_records(kind,subject,period,rule_key,id);
            UPDATE schema_version SET version=64;")?;
    }
    if version<=64 {
        tx.execute_batch("ALTER TABLE digital_assets ADD COLUMN discarded_at TEXT;
            CREATE INDEX digital_assets_inbox_visible ON digital_assets(state,discarded_at,id);
            UPDATE schema_version SET version=65;")?;
    }
    // Additive indexes are safe for existing databases; no data or schema-version changes.
    tx.execute_batch("CREATE INDEX IF NOT EXISTS perf_prostheses_order_stage ON prostheses(order_id,stage);
        CREATE INDEX IF NOT EXISTS perf_payments_invoice ON payments(invoice_id);
        CREATE INDEX IF NOT EXISTS perf_orders_dentist ON orders(dentist_id);
        CREATE INDEX IF NOT EXISTS perf_stage_history_case ON stage_history(prosthesis_id,id);
        CREATE INDEX IF NOT EXISTS perf_personnel_assignments_case ON personnel_assignments(prosthesis_id,id);")?;
    super::reference::seed_inspection_templates(&tx)?;
    super::reference::seed_staff_functions(&tx)?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
// Reverse only the additive changes on a synthetic fixture; never downgrade a user database.
pub(crate) fn synthetic_legacy(c:&Connection,target:i64){
    for (v,sql) in [
        (65,"DROP INDEX digital_assets_inbox_visible; ALTER TABLE digital_assets DROP COLUMN discarded_at;"),
        (64,"DROP TABLE preparation_records;"),
        (63,"DROP INDEX supplier_settlements_obligation; DROP INDEX supplier_obligation_reference_active; DROP INDEX supplier_obligations_due; DROP TABLE supplier_settlements; DROP TABLE supplier_obligations;"),
        (62,"ALTER TABLE stock_receipts DROP COLUMN received_on; ALTER TABLE stock_receipts DROP COLUMN supplier_invoice_reference; ALTER TABLE stock_receipts DROP COLUMN delivery_reference;"),
        (61,"DROP INDEX stock_count_lines_session; DROP TABLE stock_count_lines; DROP INDEX stock_counts_one_open; DROP TABLE stock_counts;"),
        (60,"ALTER TABLE stock_suppliers DROP COLUMN notes; ALTER TABLE stock_suppliers DROP COLUMN registration_reference; ALTER TABLE stock_suppliers DROP COLUMN address; ALTER TABLE stock_suppliers DROP COLUMN email; ALTER TABLE stock_suppliers DROP COLUMN phone; ALTER TABLE stock_suppliers DROP COLUMN contact_name;"),
        (59,"UPDATE orders SET patient_id=NULL; DROP TABLE external_identity_mappings; DROP INDEX IF EXISTS orders_patient; ALTER TABLE orders DROP COLUMN patient_id; DROP TABLE patient_aliases; DROP TABLE patients;"),
        (58,"ALTER TABLE prostheses DROP COLUMN product_line; ALTER TABLE prostheses DROP COLUMN product_series; ALTER TABLE prostheses DROP COLUMN material_structure;"),
        (57,"DROP TABLE material_recipe_cad_sources;"),
        (56,"DROP TABLE cad_stock_mappings;"),
        (55,"DROP TABLE digital_asset_revisions;"),
        (54,"CREATE TABLE order_drafts(account_id INTEGER PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE, revision INTEGER NOT NULL CHECK(revision>0), payload TEXT NOT NULL, saved_at TEXT NOT NULL DEFAULT(datetime('now')));"),
        (53,"DROP TABLE order_drafts;"),
        (52,"DROP TABLE digital_asset_links; DROP TABLE digital_assets;"),
        (51,"DROP TABLE actual_overhead_allocations;"),
        (50,"DROP TABLE production_estimate_lines; DROP TABLE production_estimates; DROP TABLE production_recipe_lines; DROP TABLE production_recipe_revisions; DROP TABLE overhead_rates;"),
        (49,"DROP INDEX notification_identity_request; ALTER TABLE notifications DROP COLUMN identity_request_id;"),
        (48,"DROP TABLE resource_usage; DROP TABLE resource_rates; DROP TABLE cost_resources;"),
        (47,"DROP TABLE prescription_material_lines; DROP TABLE prescription_material_plans;"),
        (46,"DROP TABLE material_plan_lines; DROP TABLE material_plan_revisions;"),
        (45,"DROP INDEX stock_item_variant; ALTER TABLE stock_items DROP COLUMN variant_id; DROP TABLE product_sources; DROP TABLE product_variant_attributes; DROP TABLE product_variants;")
    ]{if target<v{c.execute_batch(sql).unwrap();}}
    c.execute("UPDATE schema_version SET version=?1",[target]).unwrap();
}

#[cfg(test)]
mod migration_integrity_tests{
    use super::*;
    fn schema(c:&Connection)->Vec<(String,String,String)>{
        let mut q=c.prepare("SELECT type,name,COALESCE(sql,'') FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' ORDER BY type,name").unwrap();
        let rows=q.query_map([],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
        rows.collect::<SqlResult<Vec<_>>>().unwrap()
    }
    fn version(c:&Connection)->i64{c.query_row("SELECT version FROM schema_version",[],|r|r.get(0)).unwrap()}
    fn integrity(c:&Connection){
        assert_eq!(c.query_row("PRAGMA integrity_check",[],|r|r.get::<_,String>(0)).unwrap(),"ok");
        assert_eq!(c.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check",[],|r|r.get::<_,i64>(0)).unwrap(),0);
    }
    fn seed_financial_records(c:&Connection){
        c.execute_batch("INSERT INTO dentists(id,name) VALUES(900,'Migration fixture');
            INSERT INTO orders(id,reference,dentist_id,received_on) VALUES(901,'MIGRATION-901',900,'2026-01-01');
            INSERT INTO prostheses(id,order_id,kind,material,tooth_numbers,stage,agreed_price_minor) VALUES(902,901,'Couronne','Zircone','11','livree',120000);
            INSERT INTO invoices(id,order_id,number,client_name,order_reference,issued_on,total_minor,discount_minor) VALUES(903,901,'MIG-903','Migration fixture','MIGRATION-901','2026-01-02',110000,10000);
            INSERT INTO invoice_lines(invoice_id,prosthesis_id,description,amount_minor,gross_minor) VALUES(903,902,'Couronne',110000,120000);
            INSERT INTO customer_receipts(id,dentist_id,amount_minor,method,reference,actor) VALUES(904,900,40000,'Espèces','','test');
            INSERT INTO payments(invoice_id,amount_minor,method,reference,receipt_id) VALUES(903,40000,'Espèces','',904);
            INSERT INTO stock_items(id,name,unit,threshold) VALUES(905,'Migration gypsum','g',1000);
            INSERT INTO stock_lots(id,item_id,batch,balance,unit_cost_minor) VALUES(906,905,'MIG',20000,321);
            INSERT INTO stock_movements(lot_id,delta,reason,prosthesis_id,consumption_cost_minor) VALUES(906,-1000,'Test',902,321);
            INSERT INTO production_cost_entries(prosthesis_id,category,description,amount_minor,actor) VALUES(902,'other','Legacy cost',500,'test');
            INSERT INTO production_cost_review(prosthesis_id,actor) VALUES(902,'test');").unwrap();
    }
    fn financial_snapshot(c:&Connection)->Vec<i64>{
        ["SELECT agreed_price_minor FROM prostheses WHERE id=902",
         "SELECT total_minor FROM invoices WHERE id=903",
         "SELECT discount_minor FROM invoices WHERE id=903",
         "SELECT amount_minor FROM invoice_lines WHERE invoice_id=903",
         "SELECT gross_minor FROM invoice_lines WHERE invoice_id=903",
         "SELECT amount_minor FROM customer_receipts WHERE id=904",
         "SELECT amount_minor FROM payments WHERE invoice_id=903",
         "SELECT balance FROM stock_lots WHERE id=906",
         "SELECT unit_cost_minor FROM stock_lots WHERE id=906",
         "SELECT consumption_cost_minor FROM stock_movements WHERE lot_id=906",
         "SELECT amount_minor FROM production_cost_entries WHERE prosthesis_id=902",
         "SELECT COUNT(*) FROM production_cost_review WHERE prosthesis_id=902"].iter().map(|sql|c.query_row(sql,[],|r|r.get::<_,i64>(0)).unwrap()).collect()
    }
    #[test]fn recent_versions_preserve_finances_and_integrity(){
        for old in 44..=SCHEMA_VERSION{
            let mut c=Connection::open_in_memory().unwrap();
            initialize_connection(&mut c).unwrap();
            let expected_schema=schema(&c);
            seed_financial_records(&c);let before=financial_snapshot(&c);
            synthetic_legacy(&c,old);
            initialize_connection(&mut c).unwrap();
            assert_eq!(version(&c),SCHEMA_VERSION,"upgrade from {old}");
            assert_eq!(financial_snapshot(&c),before,"financial data from {old}");
            // Compare object identities rather than SQL whitespace altered by SQLite ALTER TABLE.
            let ids=|v:Vec<(String,String,String)>|v.into_iter().map(|(t,n,_)|(t,n)).collect::<Vec<_>>();
            assert_eq!(ids(schema(&c)),ids(expected_schema),"schema objects from {old}");
            integrity(&c);
            let after=schema(&c);initialize_connection(&mut c).unwrap();
            assert_eq!(schema(&c),after);assert_eq!(financial_snapshot(&c),before);integrity(&c);
        }
    }
    #[test]fn patient_migration_scopes_legacy_references_to_their_dentist(){
        let mut c=Connection::open_in_memory().unwrap();initialize_connection(&mut c).unwrap();
        c.execute_batch("INSERT INTO dentists(id,name) VALUES(1,'Dentiste A'),(2,'Dentiste B');
            INSERT INTO orders(id,reference,dentist_id,received_on,patient_ref) VALUES
            (1,'PAT-A1',1,'2026-01-01','REF-7'),(2,'PAT-A2',1,'2026-01-02','REF-7'),
            (3,'PAT-B1',2,'2026-01-03','REF-7'),(4,'PAT-EMPTY',1,'2026-01-04','');").unwrap();
        synthetic_legacy(&c,58);initialize_connection(&mut c).unwrap();
        let first:i64=c.query_row("SELECT patient_id FROM orders WHERE id=1",[],|r|r.get(0)).unwrap();
        let repeat:i64=c.query_row("SELECT patient_id FROM orders WHERE id=2",[],|r|r.get(0)).unwrap();
        let other:i64=c.query_row("SELECT patient_id FROM orders WHERE id=3",[],|r|r.get(0)).unwrap();
        let blank:Option<i64>=c.query_row("SELECT patient_id FROM orders WHERE id=4",[],|r|r.get(0)).unwrap();
        assert_eq!(first,repeat);assert_ne!(first,other);assert_eq!(blank,None);
        assert_eq!(c.query_row("SELECT COUNT(*) FROM patients",[],|r|r.get::<_,i64>(0)).unwrap(),2);
        assert_eq!(c.query_row("SELECT name FROM patients WHERE id=?1",[first],|r|r.get::<_,Option<String>>(0)).unwrap(),None);
    }
    #[test]fn failed_upgrade_rolls_back_earlier_steps(){
        let mut c=Connection::open_in_memory().unwrap();initialize_connection(&mut c).unwrap();
        seed_financial_records(&c);synthetic_legacy(&c,44);
        // Deliberate name collision at version 50, after several earlier migrations.
        c.execute_batch("CREATE TABLE overhead_rates(id INTEGER PRIMARY KEY);").unwrap();
        let before=schema(&c);let data=financial_snapshot(&c);
        assert!(initialize_connection(&mut c).is_err());
        assert_eq!(version(&c),44);assert_eq!(schema(&c),before);assert_eq!(financial_snapshot(&c),data);
        assert!(c.is_autocommit());integrity(&c);
        c.execute_batch("DROP TABLE overhead_rates;").unwrap();
        initialize_connection(&mut c).unwrap();assert_eq!(version(&c),SCHEMA_VERSION);assert_eq!(financial_snapshot(&c),data);integrity(&c);
    }
    #[test]fn invalid_versions_are_rejected_without_schema_writes(){
        let mut c=Connection::open_in_memory().unwrap();initialize_connection(&mut c).unwrap();
        c.execute("UPDATE schema_version SET version=?1",[SCHEMA_VERSION+1]).unwrap();
        let before=schema(&c);
        let error=initialize_connection(&mut c).unwrap_err().to_string();
        assert!(error.contains("version plus récente"));assert!(error.contains(&format!("schéma {}",SCHEMA_VERSION+1)));
        assert_eq!(version(&c),SCHEMA_VERSION+1);assert_eq!(schema(&c),before);
        c.execute("INSERT INTO schema_version VALUES(?1)",[SCHEMA_VERSION]).unwrap();
        let error=initialize_connection(&mut c).unwrap_err().to_string();assert!(error.contains("Version de base incohérente"));
        assert_eq!(c.query_row("SELECT COUNT(*) FROM schema_version",[],|r|r.get::<_,i64>(0)).unwrap(),2);
        assert!(c.is_autocommit());
    }
}

#[cfg(test)]
mod performance_index_tests{
    use super::*;
    #[test]fn frequently_used_relationship_queries_have_indexes(){
        let mut c=Connection::open_in_memory().unwrap();initialize_connection(&mut c).unwrap();
        for (sql,index) in [
            ("SELECT id FROM prostheses WHERE order_id=1 AND stage='livree'","perf_prostheses_order_stage"),
            ("SELECT SUM(amount_minor) FROM payments WHERE invoice_id=1","perf_payments_invoice"),
            ("SELECT id FROM orders WHERE dentist_id=1","perf_orders_dentist"),
            ("SELECT * FROM stage_history WHERE prosthesis_id=1 ORDER BY id DESC","perf_stage_history_case"),
            ("SELECT * FROM personnel_assignments WHERE prosthesis_id=1 ORDER BY id DESC","perf_personnel_assignments_case")
        ]{
            let mut q=c.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
            let rows=q.query_map([],|r|r.get::<_,String>(3)).unwrap().collect::<SqlResult<Vec<_>>>().unwrap();
            assert!(rows.iter().any(|r|r.contains(index)),"{sql}: {rows:?}");
        }
    }
}
