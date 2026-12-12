//! SQLite repository facade; public API preserved during modularization.
mod connection;
#[cfg(test)]
pub(crate) use connection::synthetic_legacy;
mod digital_assets;
pub use digital_assets::*;
pub use connection::*;
mod agenda;
pub use agenda::*;
mod audit;
pub use audit::*;
mod lifecycle;
pub use lifecycle::*;
mod clients;
pub use clients::*;
mod patients;
pub use patients::*;
mod production;
pub use production::*;
mod finance;
mod preparation;
pub use preparation::*;
pub use finance::*;
mod pricing;
pub use pricing::*;
mod costing;
pub use costing::*;
mod inventory;
pub use inventory::*;
mod product_identity;
pub use product_identity::*;
mod material_plan;
pub use material_plan::*;
mod resource_cost;
pub use resource_cost::*;
mod production_plan;
pub use production_plan::*;
mod reference;
pub use reference::*;
mod workflow;
pub use workflow::*;
mod personnel;
pub use personnel::*;
pub(crate) use connection::open;

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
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
        assert!(advance(&path,p,"reception").is_err());
        assert_eq!(load_history(&path,p).unwrap().len(),1);
        assign_personnel(&path,p,person).unwrap();
        assert_eq!(load_prostheses(&path,order).unwrap()[0].personnel_id,Some(person));
        assert_eq!(load_assignments(&path,p).unwrap().len(),1);
        set_personnel_active(&path,person,false).unwrap();
        assert!(assign_personnel(&path,p,person).is_err());
        assert_eq!(load_prostheses(&path,order).unwrap()[0].technician,"Technicien A");
        assert!(advance(&path,p,"reception").is_err());
        assert_eq!(load_history(&path,p).unwrap().len(),1);
        set_personnel_active(&path,person,true).unwrap();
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
        let templates=reference_entries(&path).unwrap();
        let checks=inspection_options(&templates,"Couronne",true);
        assert!(checks.iter().any(|e|e.category=="Qualité · Fixe"));
        assert!(!checks.iter().any(|e|e.category=="Qualité · Amovible"));
        assert!(quality_approve_checked(&path,p,&templates,&Default::default(),"","test").is_err());
        let answers=checks.iter().map(|e|(e.id,true)).collect();
        quality_approve_checked(&path,p,&templates,&answers,"Contrôle conforme","test").unwrap();
        let saved=load_history(&path,p).unwrap()[0].reason.clone();
        assert!(saved.contains("Conformité à la prescription"));
        let first=checks[0];
        save_reference(&path,Some(first.id),&first.category,"Critère modifié pour test").unwrap();
        assert_eq!(load_history(&path,p).unwrap()[0].reason,saved);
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
        assert!(preview_payment(&path,PaymentTarget::Invoice(invoice.id),12001).and_then(|expected|record_payment_checked(&path,PaymentTarget::Invoice(invoice.id),12001,"Espèces","","test",&expected)).is_err());
        preview_payment(&path,PaymentTarget::Invoice(invoice.id),5000).and_then(|expected|record_payment_checked(&path,PaymentTarget::Invoice(invoice.id),5000,"Espèces","","test",&expected)).unwrap();
        assert_eq!(load_invoices(&path).unwrap()[0].paid,5000);
        preview_payment(&path,PaymentTarget::Invoice(invoice.id),7000).and_then(|expected|record_payment_checked(&path,PaymentTarget::Invoice(invoice.id),7000,"Virement","TEST","test",&expected)).unwrap();
        assert!(preview_payment(&path,PaymentTarget::Invoice(invoice.id),1).and_then(|expected|record_payment_checked(&path,PaymentTarget::Invoice(invoice.id),1,"Espèces","","test",&expected)).is_err());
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
    fn register_multiple_restorations_atomically(){
        let path=std::env::temp_dir().join(format!("novalab-multi-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        initialize(&path).unwrap();add_dentist(&path,"Dr Test").unwrap();let dentist=load_dentists(&path).unwrap()[0].id;
        let a=PrescriptionDraft{kind:"Couronne".into(),material:"Zircone".into(),teeth:"11".into(),..Default::default()};
        let b=PrescriptionDraft{kind:"Bridge".into(),material:"Céramique".into(),teeth:"21 22 23".into(),..Default::default()};
        let invalid=PrescriptionDraft{teeth:"99".into(),..b.clone()};
        assert!(create_order_with_prescriptions(&path,"INVALID",dentist,"","",&[a.clone(),invalid]).is_err());
        assert!(load_orders(&path).unwrap().is_empty());
        let grouped=register_order(&path,"MULTI",dentist,"2026-12-01","","","",&[a,b.clone()]).unwrap();
        assert_eq!(load_prostheses(&path,grouped).unwrap().len(),2);
        add_assigned_prescription(&path,grouped,&PrescriptionDraft{kind:"Facette".into(),material:"Céramique".into(),teeth:"12".into(),..Default::default()}).unwrap();
        assert_eq!(load_prostheses(&path,grouped).unwrap().len(),3);
        let id=register_order(&path,"BRIDGE",dentist,"2026-12-01","2026-12-08","PAT-42","Notes communes",&[PrescriptionDraft{agreed_price:Some(12000),..b}]).unwrap();
        let items=load_prostheses(&path,id).unwrap();assert_eq!(items.len(),1);assert_eq!(items[0].teeth,"21 22 23");
        let bridge_order=load_orders(&path).unwrap().into_iter().find(|o|o.id==id).unwrap();
        assert_eq!(bridge_order.notes,"Notes communes");assert_eq!(bridge_order.patient_ref,"PAT-42");assert_eq!(bridge_order.received,"2026-12-01");assert_eq!(items[0].agreed_price,Some(12000));
        let mut details=items[0].details.clone();
        details.line="Gamme test".into();
        details.series="Variante test".into();
        details.structure="Multicouche".into();
        details.translucency="Moyenne".into();
        let bridge=&items[0];
        edit_prescription(&path,id,bridge.id,&bridge.kind,&bridge.material,&bridge.teeth,&bridge.shade,&details,"test").unwrap();
        let saved=load_prostheses(&path,id).unwrap().remove(0);
        assert_eq!(saved.details.technical_fields(),details.technical_fields());
        assert_eq!(saved.agreed_price,Some(12000));
        edit_order_metadata(&path,id,"2026-12-02","2026-12-09","PAT-43","Notes modifiées","test").unwrap();
        assert_eq!(load_orders(&path).unwrap().into_iter().find(|o|o.id==id).unwrap().patient_ref,"PAT-43");
        assert!(edit_order_metadata(&path,id,"2026-12-10","2026-12-09","PAT-43","","test").is_err());
        for item in items{assert!(!load_history(&path,item.id).unwrap().is_empty());assert!(!item.workflow.is_empty());}
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn order_detail_groups_teeth_and_preserves_saved_workflows() {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("novalab-order-detail-{}-{unique}.db", std::process::id()));
        initialize(&path).unwrap();
        let connection = open(&path).unwrap();
        connection.execute_batch(
            "INSERT INTO dentists(id, name) VALUES (1, 'Dr Test');
             INSERT INTO orders(id, reference, dentist_id, received_on) VALUES
                 (1, 'MULTI', 1, '2026-12-01'), (2, 'OTHER', 1, '2026-12-01');
             INSERT INTO prostheses(id, order_id, kind) VALUES
                 (5, 1, 'Couronne'), (6, 2, 'Facette'), (9, 1, 'Bridge');
             INSERT INTO prosthesis_workflows(prosthesis_id, steps) VALUES
                 (9, 'reception|preparation|cad|finition|prete|livree');
             INSERT INTO prescription_units(prosthesis_id, tooth, role, shade, notes) VALUES
                 (9, 22, 'Couronne', 'A3', 'Distal'), (6, 22, 'Facette', 'A1', 'Autre commande'),
                 (9, 21, 'Couronne', 'A2', 'Mésial');",
        ).unwrap();

        assert!(load_prostheses(&path, 3).unwrap().is_empty());
        let items = load_prostheses(&path, 1).unwrap();
        assert_eq!(items.iter().map(|p| p.id).collect::<Vec<_>>(), [5, 9]);
        assert_eq!(items[0].workflow, standard());
        assert!(items[0].details.units.is_empty());
        assert_eq!(items[1].workflow.join("|"), "reception|preparation|cad|finition|prete|livree");
        let units = &items[1].details.units;
        assert_eq!(units.keys().copied().collect::<Vec<_>>(), [21, 22]);
        assert_eq!(units[&21].shade, "A2");
        assert_eq!(units[&22].notes, "Distal");

        connection.execute("UPDATE prosthesis_workflows SET steps='invalid' WHERE prosthesis_id=9", []).unwrap();
        assert!(matches!(load_prostheses(&path, 1), Err(rusqlite::Error::InvalidQuery)));
        drop(connection);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn prescription_price_integrity(){
        let path=std::env::temp_dir().join(format!("novalab-reprice-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        initialize(&path).unwrap();add_dentist(&path,"Dr Test").unwrap();let dentist=load_dentists(&path).unwrap()[0].id;
        save_tariff(&path,None,"Bridge","Zircone",800000,true,Some(200000),Some(100000),Some(0)).unwrap();
        let item=PrescriptionDraft{kind:"Bridge".into(),material:"Zircone".into(),teeth:"21 22 23".into(),..Default::default()};
        let order=register_order(&path,"REPRICE",dentist,"2026-12-01","","","",&[item]).unwrap();
        let id=load_prostheses(&path,order).unwrap()[0].id;
        let details=crate::dental_catalogue::Details::default();
        assert!(edit_prescription(&path,order,id,"Bridge","Zircone","21 22 23 24","",&details,"test").is_err());
        assert_eq!(load_prostheses(&path,order).unwrap()[0].agreed_price,Some(2400000));
        edit_prescription(&path,order,id,"Bridge","Zircone","23 22 21","",&details,"test").unwrap();
        assert_eq!(load_prostheses(&path,order).unwrap()[0].agreed_price,Some(2400000));
        edit_priced_prescription(&path,order,id,"Bridge","Zircone","21 22 23 24","",&details,"test",Some(3200000)).unwrap();
        let p=load_prostheses(&path,order).unwrap().remove(0);
        assert_eq!(p.agreed_price,Some(3200000));assert_eq!(p.estimated_cost,Some(1200000));
        let c=open(&path).unwrap();
        assert_eq!(c.query_row("SELECT agreed_quantity,agreed_unit_price_minor FROM prostheses WHERE id=?1",[id],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?))).unwrap(),(1,3200000));
        drop(c);std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn optional_default_technician(){
        let path=std::env::temp_dir().join(format!("novalab-org-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        initialize(&path).unwrap();add_dentist(&path,"Dr Test").unwrap();let dentist=load_dentists(&path).unwrap()[0].id;
        add_personnel(&path,"Technicien A","").unwrap();add_personnel(&path,"Technicien B","").unwrap();
        let people=load_personnel(&path).unwrap();let a=people[0].id;let b=people[1].id;
        let item=PrescriptionDraft{kind:"Couronne".into(),material:"Zircone".into(),teeth:"21".into(),..Default::default()};
        assert!(save_lab_organization(&path,true,None).is_err());
        save_lab_organization(&path,true,Some(a)).unwrap();
        let first=register_order(&path,"ORG-A",dentist,"2026-12-01","","","",&[item.clone()]).unwrap();
        let p=load_prostheses(&path,first).unwrap();assert_eq!(p[0].personnel_id,Some(a));let assigned=register_order(&path,"ORG-EXPLICIT",dentist,"2026-12-01","","","",&[PrescriptionDraft{personnel_id:Some(b),..item.clone()}]).unwrap();
        assert_eq!(load_prostheses(&path,assigned).unwrap()[0].personnel_id,Some(b));
        set_personnel_active(&path,a,false).unwrap();
        let second=register_order(&path,"ORG-B",dentist,"2026-12-01","","","",&[item.clone()]).unwrap();assert_eq!(load_prostheses(&path,second).unwrap()[0].personnel_id,None);
        save_lab_organization(&path,false,None).unwrap();
        let third=register_order(&path,"ORG-C",dentist,"2026-12-01","","","",&[item]).unwrap();assert_eq!(load_prostheses(&path,third).unwrap()[0].personnel_id,None);
        assert_eq!(load_prostheses(&path,first).unwrap()[0].personnel_id,Some(a));
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn commercial_snapshots_and_receipts(){
        let path=std::env::temp_dir().join(format!("novalab-commercial-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        initialize(&path).unwrap();
        add_dentist(&path,"Dr Commerce").unwrap();let dentist=load_dentists(&path).unwrap()[0].id;
        save_tariff(&path,None,"Bridge","Zircone",800000,true,Some(200000),Some(100000),Some(0)).unwrap();
        let cat=load_catalogue(&path).unwrap()[0].id;
        let item=PrescriptionDraft{kind:"Bridge".into(),material:"Zircone".into(),teeth:"21 22 23".into(),..Default::default()};
        let a=register_order(&path,"COMM-A",dentist,"2026-12-01","","","",&[item.clone()]).unwrap();
        save_client_price(&path,dentist,cat,900000).unwrap();
        let b=register_order(&path,"COMM-B",dentist,"2026-12-01","","","",&[item.clone()]).unwrap();
        remove_client_price(&path,dentist,cat).unwrap();
        save_tariff(&path,Some(cat),"Bridge","Zircone",1000000,true,Some(200000),Some(100000),Some(0)).unwrap();
        assert_eq!(load_prostheses(&path,a).unwrap()[0].agreed_price,Some(2400000));
        assert_eq!(load_prostheses(&path,b).unwrap()[0].agreed_price,Some(2700000));
        assert_eq!(tariff_history(&path).unwrap().len(),4);
        // Set delivered fixtures directly; production transitions have their own integration tests.
        let c=open(&path).unwrap();c.execute("UPDATE prostheses SET stage='livree' WHERE order_id IN (?1,?2)",rusqlite::params![a,b]).unwrap();drop(c);
        let candidates=invoice_candidates(&path).unwrap();
        let draft=candidates.iter().find(|d|d.order==a).unwrap().clone();
        assert!(issue_discounted_invoice_group(&path,&[a],"COMM-INV-A",Some(&[draft.clone()]),2400001).is_err());
        issue_discounted_invoice_group(&path,&[a],"COMM-INV-A",Some(&[draft]),400000).unwrap();
        issue_invoice(&path,b,"COMM-INV-B").unwrap();
        let invoices=load_invoices(&path).unwrap();
        let i=invoices.iter().find(|v|v.number=="COMM-INV-A").unwrap();
        let j=invoices.iter().find(|v|v.number=="COMM-INV-B").unwrap();
        let doc=invoice_document(&path,i.id).unwrap();
        assert_eq!((doc.lines[0].quantity,doc.lines[0].unit_price,doc.lines[0].gross,doc.lines[0].net),(Some(3),Some(800000),Some(2400000),2000000));
        assert_eq!(invoice_document(&path,j.id).unwrap().prior,Some(2000000));
        let preview=preview_payment(&path,PaymentTarget::Customer(dentist),2500000).unwrap();
        assert_eq!(preview.iter().map(|p|p.amount).collect::<Vec<_>>(),vec![2000000,500000]);
        let single=preview_payment(&path,PaymentTarget::Invoice(i.id),100).unwrap();
        assert!(record_payment_checked(&path,PaymentTarget::Invoice(i.id),100,"Invalid","","test",&single).is_err());
        record_payment_checked(&path,PaymentTarget::Invoice(i.id),100,"Espèces","","test",&single).unwrap();
        assert!(record_payment_checked(&path,PaymentTarget::Invoice(i.id),100,"Espèces","","test",&single).is_err());
        assert!(record_payment_checked(&path,PaymentTarget::Customer(dentist),2500000,"Espèces","","test",&preview).is_err());
        let preview=preview_payment(&path,PaymentTarget::Customer(dentist),2500000).unwrap();
        record_payment_checked(&path,PaymentTarget::Customer(dentist),2500000,"Espèces","","test",&preview).unwrap();
        let balance=customer_balances(&path).unwrap().remove(0);
        assert_eq!((balance.billed,balance.paid),(4700000,2500100));
        let f=finance(&path,"").unwrap();assert_eq!((f.billed,f.received,f.outstanding),(4700000,2500100,2199900));
        assert!(preview_payment(&path,PaymentTarget::Customer(dentist),2199901).is_err());
        let c=open(&path).unwrap();
        assert_eq!(c.query_row("SELECT COUNT(*) FROM payments WHERE receipt_id IS NOT NULL",[],|r|r.get::<_,i64>(0)).unwrap(),3);
        assert_eq!(c.query_row("SELECT COUNT(*) FROM customer_receipts",[],|r|r.get::<_,i64>(0)).unwrap(),2);
        let deposit=preview_receipt(&path,PaymentTarget::Customer(dentist),100000,Some(&[])).unwrap();
        assert_eq!(deposit.advance,100000);
        record_receipt_checked(&path,&deposit,Some(&[]),true,"Virement","BANK-ADV","test").unwrap();
        let credit=preview_advance(&path,PaymentTarget::Customer(dentist),100000,None).unwrap();
        assert_eq!(credit.available,100000);
        assert!(preview_advance(&path,PaymentTarget::Customer(dentist),100001,None).is_err());
        let received_before=finance(&path,"").unwrap().received;
        apply_advance_checked(&path,&credit,None,"test").unwrap();
        assert!(apply_advance_checked(&path,&credit,None,"test").is_err());
        assert_eq!(finance(&path,"").unwrap().received,received_before);
        assert_eq!(customer_balances(&path).unwrap()[0].advance,0);
        let plan=preview_receipt(&path,PaymentTarget::Customer(dentist),2199900,None).unwrap();
        assert_eq!(plan.advance,100000);assert_eq!(plan.allocations.iter().map(|p|p.amount).sum::<i64>(),2099900);
        assert!(record_receipt_checked(&path,&plan,None,false,"Virement","BANK-001","test").is_err());
        record_receipt_checked(&path,&plan,None,true,"Virement","BANK-001","test").unwrap();
        assert!(record_receipt_checked(&path,&plan,None,true,"Virement","BANK-001","test").is_err());
        let b=customer_balances(&path).unwrap().remove(0);assert_eq!(b.advance,100000);assert_eq!(b.paid,b.billed);
        assert_eq!(finance(&path,"").unwrap().received,4800000);
        let refund=preview_refund(&path,dentist,40000).unwrap();
        assert_eq!(refund.available,100000);
        assert!(record_refund_checked(&path,&refund,"Virement","","","test").is_err());
        record_refund_checked(&path,&refund,"Virement","REFUND-1","Retour avance","test").unwrap();
        assert!(record_refund_checked(&path,&refund,"Virement","REFUND-1","Retour avance","test").is_err());
        assert_eq!(customer_balances(&path).unwrap()[0].advance,60000);
        assert!(preview_refund(&path,dentist,60001).is_err());
        let fin=finance(&path,"").unwrap();assert_eq!((fin.received,fin.refunded,fin.outstanding),(4800000,40000,0));
        assert_eq!(advance_refunds(&path,dentist).unwrap().len(),1);
        let deposit=preview_receipt(&path,PaymentTarget::Customer(dentist),10000,Some(&[])).unwrap();
        let details=TransactionDetails{date:transaction_today(&path).unwrap(),evidence:Some(PaymentEvidence{filename:"recu.pdf".into(),media_type:"application/pdf".into(),content:b"%PDF-test".to_vec()})};
        let id=record_receipt_detailed(&path,&deposit,Some(&[]),true,"BaridiMob","000123","test",&details).unwrap();
        assert!(record_receipt_detailed(&path,&deposit,Some(&[]),true,"BaridiMob","000123","test",&details).is_err());
        assert!(record_receipt_checked(&path,&deposit,Some(&[]),true,"BaridiMob","","test").is_ok());
        let db=open(&path).unwrap();
        assert_eq!(db.query_row("SELECT reference FROM customer_receipts WHERE id=?1",[id],|r|r.get::<_,String>(0)).unwrap(),"000123");
        assert_eq!(db.query_row("SELECT COUNT(*) FROM payment_evidence WHERE receipt_id=?1",[id],|r|r.get::<_,i64>(0)).unwrap(),1);
        let date=transaction_today(&path).unwrap();
        let draft=ChequeDraft{institution:"Algérie Poste".into(),series:"AP".into(),holder:String::new(),issued_on:date.clone()};
        let details=TransactionDetails{date:date.clone(),evidence:None};
        let before=finance(&path,"").unwrap().received;
        let cheque=register_cheque(&path,dentist,50000,"000001",&draft,&details,"test").unwrap();
        assert!(register_cheque(&path,dentist,50000,"000001",&draft,&details,"test").is_err());
        assert_eq!(finance(&path,"").unwrap().received,before);
        let plan=preview_receipt(&path,PaymentTarget::Customer(dentist),50000,Some(&[])).unwrap();
        assert!(clear_cheque_checked(&path,cheque,&plan,&[],true,&date,"test").is_err());
        advance_cheque(&path,cheque,"deposited",&date,"","test").unwrap();
        assert!(clear_cheque_checked(&path,cheque,&plan,&[],false,&date,"test").is_err());
        clear_cheque_checked(&path,cheque,&plan,&[],true,&date,"test").unwrap();
        assert!(clear_cheque_checked(&path,cheque,&plan,&[],true,&date,"test").is_err());
        assert_eq!(finance(&path,"").unwrap().received,before+50000);
        let rejected=register_cheque(&path,dentist,20000,"000002",&draft,&details,"test").unwrap();
        advance_cheque(&path,rejected,"deposited",&date,"","test").unwrap();
        assert!(advance_cheque(&path,rejected,"rejected",&date,"","test").is_err());
        advance_cheque(&path,rejected,"rejected",&date,"Provision insuffisante","test").unwrap();
        assert_eq!(finance(&path,"").unwrap().received,before+50000);
        assert!(c.execute("DELETE FROM tariff_history",[]).is_err());
        drop(db);drop(c);std::fs::remove_file(path).unwrap();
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

#[cfg(test)]
mod integrated_cost_workflow_tests {
    use super::*;
    use crate::auth::{self,Role};
    struct Fixture(std::path::PathBuf);
    impl Drop for Fixture {fn drop(&mut self){let _=std::fs::remove_file(&self.0);}}
    #[test]
    fn prescription_to_paid_invoice_with_complete_costs(){
        let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let db=Fixture(std::env::temp_dir().join(format!("novalab-e2e-{}-{nonce}.db",std::process::id())));
        let path=&db.0;
        initialize(path).unwrap();
        auth::create(path,None,"admin","Test-only-password-123",Role::Admin).unwrap();
        let admin=auth::login(path,"admin","Test-only-password-123").unwrap();
        add_dentist(path,"Dr Integration").unwrap();let dentist=load_dentists(path).unwrap()[0].id;
        add_personnel(path,"Technicien intégration","Céramique").unwrap();let person=load_personnel(path).unwrap()[0].id;
        // 10 g at 100 DA/g; all monetary amounts are centimes.
        let (item,lot)=receive_stock_purchase(path,&admin,StockReceipt{code:"E2E-GYP",item:ReceiptItem::New{name:"Gypse test",unit:"g",threshold:1000},batch:"E2E-LOT",expiry:"",quantity:10000},PurchaseDetails{supplier:"Test supplier",manufacturer:"",package:Some((10000,1)),total:Some(100000),..Default::default()}).unwrap();
        assert_eq!(stock_lots(path,item).unwrap()[0].unit_cost,Some(10000));
        save_material_recipe(path,&admin,"Couronne","Zircone","",&[RecipeLine{item,quantity:2000,per_element:true,waste_bps:0}]).unwrap();
        let worker=create_cost_resource(path,&admin,"labour","Technicien intégration",Some(person)).unwrap();
        let machine=create_cost_resource(path,&admin,"machine","Machine test",None).unwrap();
        let worker_rate=save_resource_rate(path,&admin,worker,&RateBasis::Manual{hourly:60000}).unwrap();
        let machine_rate=save_resource_rate(path,&admin,machine,&RateBasis::Manual{hourly:120000}).unwrap();
        let overhead_rate_id=save_overhead_rate(path,&admin,36000000,120000).unwrap(); // 18000 centimes/hour
        save_production_recipe(path,&admin,"Couronne","Zircone","",&ProductionRecipe{
            labour_complete:true,machine_complete:true,overhead_complete:true,
            overhead_fixed_minutes:30,overhead_element_minutes:0,
            resources:vec![PlannedResourceTime{resource:worker,fixed_minutes:30,element_minutes:0},PlannedResourceTime{resource:machine,fixed_minutes:15,element_minutes:0}]
        }).unwrap();
        let order=register_order(path,"E2E-COST",dentist,"2026-01-01","2027-01-01","TEST","",&[PrescriptionDraft{
            kind:"Couronne".into(),material:"Zircone".into(),teeth:"11".into(),shade:"A2".into(),
            agreed_price:Some(150000),personnel_id:Some(person),..Default::default()
        }]).unwrap();
        let p=load_prostheses(path,order).unwrap()[0].id;
        let planned=recorded_cost(path,p).unwrap().production_estimate.unwrap();
        assert_eq!((planned.material,planned.labour,planned.machine,planned.overhead),(Some(20000),Some(30000),Some(30000),Some(9000)));
        assert_eq!(planned.total(),Some(89000));
        assert_eq!(stock_lots(path,item).unwrap()[0].balance,10000);
        assert!(review_recorded_cost(path,p,"admin").is_err());
        assert!(issue_discounted_invoice_group(path,&[order],"E2E-INV",None,10000).is_err());
        advance(path,p,"reception").unwrap();
        let stage=load_prostheses(path,order).unwrap()[0].stage.clone();
        assert!(consume_for_prosthesis(path,&admin,order,p,&stage,lot,11000,"E2E-GYP").is_err());
        assert_eq!(stock_lots(path,item).unwrap()[0].balance,10000);
        consume_for_prosthesis(path,&admin,order,p,&stage,lot,2500,"E2E-GYP").unwrap();
        assert_eq!(stock_lots(path,item).unwrap()[0].balance,7500);
        assert_eq!(lot_uses(path,lot).unwrap()[0].prosthesis,p);
        record_resource_usage(path,&admin,p,worker,worker_rate,40,"Travail").unwrap();
        record_resource_usage(path,&admin,p,machine,machine_rate,15,"Usinage").unwrap();
        record_actual_overhead(path,&admin,p,None,Some(overhead_rate_id),30,"Temps imputé").unwrap();
        // Historical snapshots must not follow subsequent rate changes.
        set_lot_cost(path,lot,20000,"admin").unwrap();
        let new_rate=save_resource_rate(path,&admin,worker,&RateBasis::Manual{hourly:90000}).unwrap();
        assert_ne!(worker_rate,new_rate);
        assert!(record_resource_usage(path,&admin,p,worker,worker_rate,10,"Taux périmé").is_err());
        assert_eq!(recorded_cost(path,p).unwrap().total(),Some(104000));
        for stage in STAGES.iter().skip(1).take(3){advance(path,p,stage).unwrap();}
        let templates=reference_entries(path).unwrap();
        let answers=inspection_options(&templates,"Couronne",true).iter().map(|e|(e.id,true)).collect();
        quality_approve_checked(path,p,&templates,&answers,"Conforme","admin").unwrap();
        advance(path,p,"prete").unwrap();
        review_recorded_cost(path,p,"admin").unwrap();
        let actual=recorded_cost(path,p).unwrap();
        assert_eq!(actual.full_actual(),Some(104000));assert_eq!(actual.full_variance(),Some(15000));
        issue_discounted_invoice_group(path,&[order],"E2E-INV",None,10000).unwrap();
        let invoice=load_invoices(path).unwrap().remove(0);
        assert_eq!(invoice.total,140000);
        assert!(issue_discounted_invoice_group(path,&[order],"E2E-DUP",None,0).is_err());
        let deposit=preview_receipt(path,PaymentTarget::Invoice(invoice.id),60000,None).unwrap();
        record_receipt_checked(path,&deposit,None,false,"Espèces","","admin").unwrap();
        let f=finance(path,"").unwrap();assert_eq!((f.billed,f.received,f.outstanding),(140000,60000,80000));
        assert_eq!(f.comparison.margin(),Some(36000));
        assert_eq!(f.comparison.planned_margin(),Some(51000));
        assert_eq!(f.comparison.variance(),Some(15000));
        let balance=preview_receipt(path,PaymentTarget::Invoice(invoice.id),80000,None).unwrap();
        record_receipt_checked(path,&balance,None,false,"BaridiMob","E2E-PAY-1","admin").unwrap();
        let f=finance(path,"").unwrap();assert_eq!((f.billed,f.received,f.outstanding),(140000,140000,0));
        assert_eq!(f.comparison.margin(),Some(36000)); // payment does not change production margin
        assert_eq!(f.comparison.verified,1);
        // Any actual-cost correction invalidates the review and removes the case from verified margin.
        add_recorded_cost(path,p,"Correction documentée",None,1000,"admin").unwrap();
        assert_eq!(finance(path,"").unwrap().comparison.margin(),None);
        review_recorded_cost(path,p,"admin").unwrap();
        assert_eq!(finance(path,"").unwrap().comparison.margin(),Some(35000));
        initialize(path).unwrap();
        let c=open(path).unwrap();
        assert_eq!(c.query_row("PRAGMA integrity_check",[],|r|r.get::<_,String>(0)).unwrap(),"ok");
        assert_eq!(c.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check",[],|r|r.get::<_,i64>(0)).unwrap(),0);
    }
}

#[cfg(test)]
mod laboratory_performance_benchmarks{
    use super::*;
    use std::{path::PathBuf,time::Instant};
    struct Fixture(PathBuf);
    impl Drop for Fixture{fn drop(&mut self){let _=std::fs::remove_file(&self.0);}}
    fn measure<T>(label:&str,mut task:impl FnMut()->T)->T{
        // Warm-up followed by five independent calls, including connection opening.
        let _=task();
        let mut elapsed=Vec::with_capacity(5);
        let mut last=None;
        for _ in 0..5{
            let start=Instant::now();
            let result=std::hint::black_box(task());
            elapsed.push(start.elapsed().as_secs_f64()*1000.0);
            last=Some(result);
        }
        elapsed.sort_by(f64::total_cmp);
        println!("NOVALAB_BENCH {label}: median={:.3} ms min={:.3} ms max={:.3} ms",elapsed[2],elapsed[0],elapsed[4]);
        last.unwrap()
    }
    #[test]
    #[ignore="explicit hosted performance benchmark; not part of ordinary regression tests"]
    fn laboratory_scale_benchmark(){
        let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let fixture=Fixture(std::env::temp_dir().join(format!("novalab-bench-{}-{nonce}.db",std::process::id())));
        let path=&fixture.0;initialize(path).unwrap();
        crate::auth::create(path,None,"admin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        let admin=crate::auth::login(path,"admin","Test-only-password-123").unwrap();
        // Direct SQL only for deterministic fixture generation, never a production import path.
        let c=open(path).unwrap();
        c.execute_batch("BEGIN IMMEDIATE;
          WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<100)
          INSERT INTO dentists(id,name) SELECT i,'Fixture dentist '||i FROM n;
          WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<5000)
          INSERT INTO orders(id,reference,dentist_id,received_on) SELECT i,'BENCH-'||i,1+(i-1)%100,'2026-01-01' FROM n;
          WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<10000)
          INSERT INTO prostheses(id,order_id,kind,material,tooth_numbers,stage,agreed_price_minor)
          SELECT i,(i+1)/2,'Couronne','Zircone','11',CASE WHEN i<=8000 THEN 'livree' ELSE 'fabrication' END,150000 FROM n;
          INSERT INTO stage_history(prosthesis_id,new_stage) SELECT id,'reception' FROM prostheses;
          INSERT INTO stage_history(prosthesis_id,new_stage) SELECT id,stage FROM prostheses;
          INSERT INTO invoices(id,order_id,number,client_name,order_reference,issued_on,total_minor)
          SELECT id,id,'BENCH-INV-'||id,'Fixture dentist',reference,'2026-01-02',300000 FROM orders WHERE id<=3500;
          INSERT INTO invoice_lines(invoice_id,prosthesis_id,description,amount_minor,gross_minor)
          SELECT order_id,id,'Fixture crown',150000,150000 FROM prostheses WHERE order_id<=3500;
          INSERT INTO payments(invoice_id,amount_minor,method,reference,paid_on)
          SELECT id,100000,'Espèces','','2026-01-03' FROM invoices;
          INSERT INTO payments(invoice_id,amount_minor,method,reference,paid_on)
          SELECT id,200000,'Espèces','','2026-01-04' FROM invoices WHERE id<=2500;
          WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<500)
          INSERT INTO stock_items(id,name,unit,threshold) SELECT i,'Fixture material '||i,'g',1000 FROM n;
          WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<2000)
          INSERT INTO stock_lots(id,item_id,batch,balance,unit_cost_minor) SELECT i,1+(i-1)%500,'LOT-'||i,10000,10000 FROM n;
          WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<20000)
          INSERT INTO stock_movements(lot_id,delta,reason,prosthesis_id,consumption_cost_minor)
          SELECT 1+(i-1)%2000,-1000,'Fixture consumption',1+(i-1)%8000,10000 FROM n;
          COMMIT;").unwrap();
        assert_eq!(c.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check",[],|r|r.get::<_,i64>(0)).unwrap(),0);
        println!("NOVALAB_FIXTURE dentists=100 orders=5000 prostheses=10000 invoices=3500 payments=6000 stock_items=500 lots=2000 movements=20000");
        drop(c);
        let orders=measure("orders",||load_orders(path).unwrap());assert_eq!(orders.len(),5000);
        let registry=measure("registry",||registry_prostheses(path).unwrap());assert_eq!(registry.values().map(Vec::len).sum::<usize>(),10000);
        let invoices=measure("invoices",||load_invoices(path).unwrap());assert_eq!(invoices.len(),3500);
        assert_eq!(invoices.iter().map(|i|i.paid).sum::<i64>(),850000000);
        let candidates=measure("invoice_candidates",||invoice_candidates(path).unwrap());assert_eq!(candidates.len(),500);
        let stock=measure("stock",||stock_items(path).unwrap());assert_eq!(stock.len(),500);
        measure("stock_alert_sync",||sync_stock_alerts(path,&admin).unwrap());
        let fin=measure("finance_all",||finance(path,"").unwrap());assert_eq!((fin.billed,fin.received,fin.outstanding),(1050000000,850000000,200000000));
        let fin=measure("finance_month",||finance(path,"2026-01").unwrap());assert_eq!(fin.billed,1050000000);
        // Controlled same-process A/B: remove only the payment index on this disposable fixture.
        let c=open(path).unwrap();c.execute_batch("DROP INDEX perf_payments_invoice;").unwrap();drop(c);
        let invoices=measure("invoices_without_payment_index",||load_invoices(path).unwrap());
        assert_eq!(invoices.iter().map(|i|i.paid).sum::<i64>(),850000000);
        initialize(path).unwrap();
        let _=measure("invoices_index_restored",||load_invoices(path).unwrap());
        let c=open(path).unwrap();assert_eq!(c.query_row("PRAGMA integrity_check",[],|r|r.get::<_,String>(0)).unwrap(),"ok");
    }
}
