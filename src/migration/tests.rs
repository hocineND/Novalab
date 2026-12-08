#[cfg(test)]
mod dataset_tests{
    use crate::migration::*;
    #[test]fn products_orders(){
        let dir=std::env::temp_dir().join(format!("novalab-orders-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let db=dir.join("data/test.sqlite");let f=dir.join("input.csv");
        crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        std::fs::write(&f,"legacy_id;name\n1;Dr Exemple\n").unwrap();
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Clients).unwrap();
        std::fs::write(&f,"legacy_id;kind;material;price_dzd\n5;Couronne;Zircone;12000,50\n").unwrap();
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Products).unwrap().new,1);
        assert!(crate::database::load_catalogue(&db).unwrap().is_empty());
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Products).unwrap();
        assert_eq!(crate::database::load_catalogue(&db).unwrap()[0].price_minor,1200050);
        std::fs::write(&f,"legacy_id;client_id;product_id;received_on;due_on;quantity;stage\n8;1;5;2020-01-01;2020-01-10;2;livree\n").unwrap();
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Orders).unwrap();
        let order=crate::database::load_orders(&db).unwrap().remove(0);
        assert_eq!(order.total,2);assert_eq!(order.status,"delivered");
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Orders).unwrap().unchanged,1);
        assert!(crate::database::issue_invoice(&db,order.id,"TEST").is_err());
        std::fs::write(&f,"legacy_id;order_id;number;issued_on;total_dzd;balance_dzd\n20;8;OLD-20;2020-01-11;20000;5000\n").unwrap();
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Invoices).unwrap();
        let invoice=crate::database::load_invoices(&db).unwrap().remove(0);
        assert_eq!(invoice.total,2000000);
        assert!(crate::database::record_payment(&db,invoice.id,100,"Espèces","").is_err());
        assert!(reconciliation(&db).unwrap()[0].contains("ÉCART"));
        std::fs::write(&f,"legacy_id;invoice_id;paid_on;amount_dzd;method;reference\n30;20;2020-01-12;15000;Espèces;OLD-P\n").unwrap();
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Payments).unwrap();
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Payments).unwrap().unchanged,1);
        assert!(reconciliation(&db).unwrap()[0].ends_with("OK"));
        crate::database::record_payment(&db,invoice.id,100,"Espèces","").unwrap();
        std::fs::write(&f,"legacy_id;client_id;product_id;received_on;due_on;quantity;stage\n9;99;5;2020-01-01;;1;reception\n").unwrap();
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Orders).unwrap().conflicts,1);
        assert_eq!(crate::database::load_orders(&db).unwrap().len(),1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod stock_expense_tests {
    use crate::migration::*;
    #[test]fn stock_expense_import(){
        let dir=std::env::temp_dir().join(format!("novalab-stock-import-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let db=dir.join("data/test.sqlite");let f=dir.join("import.csv");
        crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        std::fs::write(&f,"legacy_id;category;description;spent_on;amount_dzd\n1;Matériaux;Résine;2020-05-01;1200,50\n").unwrap();
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Expenses).unwrap().new,1);
        assert!(crate::database::load_expenses(&db).unwrap().is_empty());
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Expenses).unwrap();
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Expenses).unwrap().unchanged,1);
        std::fs::write(&f,"legacy_id;name;unit;threshold;batch;expiry;quantity\n1;Zircone;g;2;LOT-A;;10,125\n2;Zircone;g;2;LOT-B;2000-01-01;5\n").unwrap();
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Stock).unwrap();
        let items=crate::database::stock_items(&db).unwrap();
        assert_eq!(items.len(),1);assert_eq!(items[0].balance,10125);
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Stock).unwrap().unchanged,2);
        std::fs::write(&f,"legacy_id;name;unit;threshold;batch;expiry;quantity\n3;Zircone;g;2;LOT-A;;8\n").unwrap();
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Stock).unwrap().conflicts,1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod detail_agenda_tests{
    use crate::migration::*;
    #[test]fn detail_and_agenda(){
        let dir=std::env::temp_dir().join(format!("novalab-details-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let db=dir.join("data/test.sqlite");let f=dir.join("import.csv");
        crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        for (dataset,content) in [
            (Dataset::Clients,"legacy_id;name\n1;Dr Exemple\n"),
            (Dataset::Products,"legacy_id;kind;material;price_dzd\n1;Couronne;Zircone;1000\n"),
            (Dataset::Orders,"legacy_id;client_id;product_id;received_on;due_on;quantity;stage\n1;1;1;2020-01-01;;2;livree\n"),
            (Dataset::Prostheses,"legacy_id;order_id;unit_index;teeth;shade;technician;batch\n5;1;2;21;A2;Technicien A;LOT-A\n"),
            (Dataset::Agenda,"legacy_id;title;date;time;done\n1;Livraison laboratoire;2020-01-02;09:30;1\n")
        ]{
            std::fs::write(&f,content).unwrap();
            assert_eq!(preview_dataset(&db,&f,"prolab",dataset).unwrap().new,1);
            import_dataset(&db,&f,"prolab","testadmin",dataset).unwrap();
            assert_eq!(preview_dataset(&db,&f,"prolab",dataset).unwrap().unchanged,1);
        }
        let order=crate::database::load_orders(&db).unwrap().remove(0);
        let p=crate::database::load_prostheses(&db,order.id).unwrap();
        assert_eq!(p.len(),2);assert_eq!(p.iter().filter(|x|x.teeth=="21").count(),1);
        assert!(crate::database::load_agenda(&db).unwrap()[0].done);
        std::fs::write(&f,"legacy_id;order_id;unit_index;teeth;shade;technician;batch\n6;1;2;22;;;;\n").unwrap();
        assert!(preview_dataset(&db,&f,"prolab",Dataset::Prostheses).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
