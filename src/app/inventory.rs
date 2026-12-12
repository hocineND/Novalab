//! Inventory and material movement events.
use crate::{auth::Role,database};
use super::{App,Message,Page,refresh};
use crate::{quantity,date_valid};

fn clear_purchase(i:&mut super::state::InventoryState){
    i.receipt_supplier.clear();i.receipt_manufacturer.clear();i.receipt_pack_size.clear();i.receipt_pack_count.clear();i.receipt_purchase_total.clear();i.receipt_delivery_reference.clear();i.receipt_supplier_invoice_reference.clear();i.receipt_received_on.clear();i.receipt_packages=false;
}
fn clear_receipt_line(i:&mut super::state::InventoryState){
    i.online_job=None;i.online_result=None;i.online_source=None;i.product=Default::default();i.scan_match=None;i.receipt_item=None;i.receipt_new=false;
    i.receipt_manufacturer.clear();i.receipt_pack_size.clear();i.receipt_pack_count.clear();i.receipt_purchase_total.clear();i.receipt_packages=false;
    i.receipt_name.clear();i.receipt_unit.clear();i.receipt_threshold.clear();i.receipt_batch.clear();i.receipt_expiry.clear();i.receipt_quantity.clear();
}
fn obligation_draft_dirty(i:&super::state::InventoryState)->bool{
    !i.obligation_reference.is_empty()||!i.obligation_issued_on.is_empty()||!i.obligation_due_on.is_empty()||!i.obligation_total.is_empty()||!i.obligation_note.is_empty()||i.supplier_payment_id.is_some()||i.supplier_void_payment.is_some()||i.supplier_void_obligation.is_some()
}
pub(super) fn clear_scan(a:&mut App){
    let i=&mut a.inventory;clear_purchase(i);
    i.online_job=None;i.online_result=None;i.online_source=None;i.product=Default::default();i.scan_open=false;i.scan_code.clear();i.scan_match=None;i.receipt_item=None;i.receipt_new=false;
    i.receipt_name.clear();i.receipt_unit.clear();i.receipt_threshold.clear();i.receipt_batch.clear();i.receipt_expiry.clear();i.receipt_quantity.clear();
}

// All events arrive after central authorization.
pub(super) fn handle(a:&mut App,msg:Message,role:Role){
    let Some(db)=a.path.clone() else{return;};let p=db.as_path();
    if a.inventory.recipe.open && matches!(&msg,Message::ToggleStockScan|Message::ToggleStockCreate|Message::StartStockTemplate(_)){a.message="Fermez le modèle avant une réception ou création d’article.".into();return;}
    if a.inventory.count_session.is_some()&&matches!(&msg,Message::ToggleStockScan|Message::ToggleStockCreate|Message::StartStockTemplate(_)|Message::ConfirmStockReceipt|Message::AddStockItem|Message::AddStockLot|Message::MoveStock(_)){a.message="Terminez ou annulez l’inventaire physique avant de modifier les quantités.".into();return;}
    match msg{
        Message::StartInventoryCount=>{
            if role!=Role::Admin||a.page!=Page::Stock||a.inventory.count_session.is_some(){return;}
            if a.inventory.recipe.open||a.inventory.scan_open||a.inventory.create_item_open||a.plan_editor.open{a.message="Fermez la saisie en cours avant de démarrer l’inventaire.".into();return;}
            match database::start_inventory_count(p,a.account.as_ref().unwrap()){Ok(_)=>{a.message="Comptage ouvert. Les quantités restent inchangées jusqu’à confirmation.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},Err(e)=>a.message=e}
        },
        Message::InventoryCountQuantity(line,value)=>{if role==Role::Admin&&a.page==Page::Stock&&a.inventory.count_session.is_some()&&a.inventory.count_lines.iter().any(|entry|entry.id==line){a.inventory.count_values.insert(line,value.chars().take(32).collect());}},
        Message::InventoryCountReason(value)=>{if role==Role::Admin&&a.page==Page::Stock&&a.inventory.count_session.is_some(){a.inventory.count_reason=value.chars().take(500).collect();}},
        Message::SaveInventoryCount=>{
            if role!=Role::Admin||a.page!=Page::Stock{return;}let Some(session)=a.inventory.count_session.as_ref() else{return;};
            let mut rows=Vec::with_capacity(a.inventory.count_lines.len());
            for line in &a.inventory.count_lines{let value=a.inventory.count_values.get(&line.id).map(String::as_str).unwrap_or("").trim();let parsed=if value.is_empty(){None}else if let Some(n)=crate::quantity(value){if n<0{a.message="La quantité comptée ne peut pas être négative.".into();return;}Some(n)}else{a.message="Vérifiez les quantités saisies.".into();return;};rows.push((line.id,parsed));}
            match database::save_inventory_count_entries(p,a.account.as_ref().unwrap(),session.id,&rows){Ok(())=>{a.message="Comptage enregistré ; aucun mouvement de stock n’a encore été créé.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},Err(e)=>a.message=e}
        },
        Message::ConfirmInventoryCount=>{
            if role!=Role::Admin||a.page!=Page::Stock{return;}let Some(session)=a.inventory.count_session.as_ref() else{return;};
            if a.inventory.count_reason.trim().is_empty(){a.message="Indiquez le motif de validation de l’inventaire.".into();return;}
            let mut rows=Vec::with_capacity(a.inventory.count_lines.len());
            for line in &a.inventory.count_lines{let value=a.inventory.count_values.get(&line.id).map(String::as_str).unwrap_or("").trim();let Some(n)=crate::quantity(value)else{a.message="Comptez chaque lot et vérifiez les quantités.".into();return;};if n<0{a.message="La quantité comptée ne peut pas être négative.".into();return;}rows.push((line.id,Some(n)));}
            match database::save_inventory_count_entries(p,a.account.as_ref().unwrap(),session.id,&rows).and_then(|()|database::post_inventory_count(p,a.account.as_ref().unwrap(),session.id,&a.inventory.count_reason)){Ok(())=>{a.message="Inventaire confirmé. Les écarts sont inscrits dans l’historique des mouvements.".into();a.inventory.count_session=None;if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},Err(e)=>a.message=e}
        },
        Message::RequestCancelInventoryCount=>{if role==Role::Admin&&a.page==Page::Stock&&a.inventory.count_session.is_some(){a.inventory.count_cancel_confirm=true;}},
        Message::KeepInventoryCount=>{if role==Role::Admin&&a.page==Page::Stock{a.inventory.count_cancel_confirm=false;}},
        Message::CancelInventoryCount=>{
            if role!=Role::Admin||a.page!=Page::Stock||!a.inventory.count_cancel_confirm{return;}let Some(session)=a.inventory.count_session.as_ref() else{return;};
            match database::cancel_inventory_count(p,a.account.as_ref().unwrap(),session.id){Ok(())=>{a.inventory.count_session=None;a.message="Session d’inventaire annulée ; aucun stock n’a été modifié.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},Err(e)=>a.message=e}
        },
        Message::ToggleSuppliers=>{if role==Role::Admin&&a.page==Page::Stock{if a.inventory.suppliers_open&&obligation_draft_dirty(&a.inventory){a.message="Enregistrez ou annulez la saisie financière avant de fermer les fournisseurs.".into();return;}a.inventory.suppliers_open=!a.inventory.suppliers_open;if !a.inventory.suppliers_open{a.inventory.supplier_obligations_open=false;a.inventory.obligation_supplier=None;}a.inventory.supplier_id=None;a.inventory.supplier_name.clear();a.inventory.supplier_contact.clear();a.inventory.supplier_phone.clear();a.inventory.supplier_email.clear();a.inventory.supplier_address.clear();a.inventory.supplier_registration.clear();a.inventory.supplier_notes.clear();}},
        Message::SelectSupplier(id)=>{if role!=Role::Admin||a.page!=Page::Stock||!a.inventory.suppliers_open{return;}let Some(s)=a.inventory.supplier_records.iter().find(|s|s.id==id)else{return;};a.inventory.supplier_id=Some(id);a.inventory.supplier_name=s.name.clone();a.inventory.supplier_contact=s.contact_name.clone();a.inventory.supplier_phone=s.phone.clone();a.inventory.supplier_email=s.email.clone();a.inventory.supplier_address=s.address.clone();a.inventory.supplier_registration=s.registration_reference.clone();a.inventory.supplier_notes=s.notes.clone();},
        Message::NewSupplier=>{if role!=Role::Admin||a.page!=Page::Stock{return;}a.inventory.suppliers_open=true;a.inventory.supplier_id=None;a.inventory.supplier_name.clear();a.inventory.supplier_contact.clear();a.inventory.supplier_phone.clear();a.inventory.supplier_email.clear();a.inventory.supplier_address.clear();a.inventory.supplier_registration.clear();a.inventory.supplier_notes.clear();},
        Message::SupplierName(v)=>{if role==Role::Admin&&a.page==Page::Stock&&a.inventory.supplier_id.is_none(){a.inventory.supplier_name=v.chars().take(160).collect();}},
        Message::SupplierContact(v)=>{if role==Role::Admin&&a.page==Page::Stock{a.inventory.supplier_contact=v.chars().take(500).collect();}},
        Message::SupplierPhone(v)=>{if role==Role::Admin&&a.page==Page::Stock{a.inventory.supplier_phone=v.chars().take(500).collect();}},
        Message::SupplierEmail(v)=>{if role==Role::Admin&&a.page==Page::Stock{a.inventory.supplier_email=v.chars().take(500).collect();}},
        Message::SupplierAddress(v)=>{if role==Role::Admin&&a.page==Page::Stock{a.inventory.supplier_address=v.chars().take(500).collect();}},
        Message::SupplierRegistration(v)=>{if role==Role::Admin&&a.page==Page::Stock{a.inventory.supplier_registration=v.chars().take(500).collect();}},
        Message::SupplierNotes(v)=>{if role==Role::Admin&&a.page==Page::Stock{a.inventory.supplier_notes=v.chars().take(500).collect();}},
        Message::SaveSupplier=>{
            if role!=Role::Admin||a.page!=Page::Stock||!a.inventory.suppliers_open{return;}
            match database::save_stock_supplier(p,a.account.as_ref().unwrap(),a.inventory.supplier_id,&a.inventory.supplier_name,&a.inventory.supplier_contact,&a.inventory.supplier_phone,&a.inventory.supplier_email,&a.inventory.supplier_address,&a.inventory.supplier_registration,&a.inventory.supplier_notes){
                Ok(id)=>{a.inventory.supplier_id=Some(id);a.message="Fiche fournisseur enregistrée. Les achats passés restent inchangés.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},Err(e)=>a.message=e,
            }
        },
        Message::CancelSupplier=>{if role==Role::Admin&&a.page==Page::Stock{if obligation_draft_dirty(&a.inventory){a.message="Enregistrez ou annulez la saisie financière avant de fermer les fournisseurs.".into();return;}a.inventory.suppliers_open=false;a.inventory.supplier_obligations_open=false;a.inventory.obligation_supplier=None;a.inventory.supplier_id=None;a.inventory.supplier_name.clear();a.inventory.supplier_contact.clear();a.inventory.supplier_phone.clear();a.inventory.supplier_email.clear();a.inventory.supplier_address.clear();a.inventory.supplier_registration.clear();a.inventory.supplier_notes.clear();}},
        Message::ToggleSupplierObligations=>{if role==Role::Admin&&a.page==Page::Stock&&a.inventory.suppliers_open{if a.inventory.supplier_obligations_open&&obligation_draft_dirty(&a.inventory){a.message="Enregistrez ou annulez la saisie financière avant de fermer cet espace.".into();return;}a.inventory.supplier_obligations_open=!a.inventory.supplier_obligations_open;if a.inventory.supplier_obligations_open{a.inventory.obligation_supplier=a.inventory.supplier_id;}else{a.inventory.supplier_payment_id=None;a.inventory.supplier_void_payment=None;a.inventory.supplier_void_obligation=None;}}},
        Message::FilterSupplierObligations(id)=>{if role==Role::Admin&&a.page==Page::Stock&&a.inventory.supplier_obligations_open&&id.map_or(true,|id|a.inventory.supplier_records.iter().any(|s|s.id==id)){a.inventory.supplier_obligation_filter=id;}},
        Message::ObligationSupplier(id)=>{if role==Role::Admin&&a.inventory.supplier_obligations_open&&a.inventory.supplier_records.iter().any(|s|s.id==id){a.inventory.obligation_supplier=Some(id);}},
        Message::ObligationReference(v)=>{if role==Role::Admin&&a.inventory.supplier_obligations_open{a.inventory.obligation_reference=v.chars().take(160).collect();}},
        Message::ObligationIssued(v)=>{if role==Role::Admin&&a.inventory.supplier_obligations_open{a.inventory.obligation_issued_on=v.chars().take(10).collect();}},
        Message::ObligationDue(v)=>{if role==Role::Admin&&a.inventory.supplier_obligations_open{a.inventory.obligation_due_on=v.chars().take(10).collect();}},
        Message::ObligationTotal(v)=>{if role==Role::Admin&&a.inventory.supplier_obligations_open{a.inventory.obligation_total=v.chars().take(32).collect();}},
        Message::ObligationNote(v)=>{if role==Role::Admin&&a.inventory.supplier_obligations_open{a.inventory.obligation_note=v.chars().take(500).collect();}},
        Message::SaveSupplierObligation=>{
            if role!=Role::Admin||a.page!=Page::Stock||!a.inventory.supplier_obligations_open{return;}
            let Some(supplier)=a.inventory.obligation_supplier else{a.message="Choisissez le fournisseur de cette pièce.".into();return;};
            let Some(total)=database::parse_price(&a.inventory.obligation_total)else{a.message="Montant de la pièce invalide.".into();return;};
            match database::create_supplier_obligation(p,a.account.as_ref().unwrap(),supplier,&a.inventory.obligation_reference,&a.inventory.obligation_issued_on,&a.inventory.obligation_due_on,total,&a.inventory.obligation_note){
                Ok(_)=>{a.inventory.obligation_reference.clear();a.inventory.obligation_issued_on.clear();a.inventory.obligation_due_on.clear();a.inventory.obligation_total.clear();a.inventory.obligation_note.clear();a.message="Pièce fournisseur enregistrée comme obligation à régler. Aucun stock ni dépense n’a été modifié.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},Err(e)=>a.message=e,
            }
        },
        Message::CancelSupplierObligationDraft=>{if role==Role::Admin&&a.page==Page::Stock{a.inventory.obligation_supplier=a.inventory.supplier_id;a.inventory.obligation_reference.clear();a.inventory.obligation_issued_on.clear();a.inventory.obligation_due_on.clear();a.inventory.obligation_total.clear();a.inventory.obligation_note.clear();}},
        Message::OpenSupplierPayment(id)=>{
            if role!=Role::Admin||a.page!=Page::Stock||!a.inventory.supplier_obligations_open{return;}
            let Some(o)=a.inventory.supplier_obligations.iter().find(|o|o.id==id&&!o.voided&&o.balance>0)else{return;};
            a.inventory.supplier_payment_id=Some(id);a.inventory.supplier_payment_amount=super::commercial::price_input(Some(o.balance));a.inventory.supplier_payment_date=database::transaction_today(p).unwrap_or_default();a.inventory.supplier_payment_method="Espèces".into();a.inventory.supplier_payment_reference.clear();
        },
        Message::SupplierPaymentAmount(v)=>{if role==Role::Admin&&a.inventory.supplier_payment_id.is_some(){a.inventory.supplier_payment_amount=v.chars().take(32).collect();}},
        Message::SupplierPaymentDate(v)=>{if role==Role::Admin&&a.inventory.supplier_payment_id.is_some(){a.inventory.supplier_payment_date=v.chars().take(10).collect();}},
        Message::SupplierPaymentMethod(v)=>{if role==Role::Admin&&a.inventory.supplier_payment_id.is_some()&&database::PAYMENT_METHODS.contains(&v.as_str()){a.inventory.supplier_payment_method=v;}},
        Message::SupplierPaymentReference(v)=>{if role==Role::Admin&&a.inventory.supplier_payment_id.is_some(){a.inventory.supplier_payment_reference=v.chars().take(160).collect();}},
        Message::CancelSupplierPayment=>{if role==Role::Admin{a.inventory.supplier_payment_id=None;a.inventory.supplier_payment_amount.clear();a.inventory.supplier_payment_date.clear();a.inventory.supplier_payment_reference.clear();}},
        Message::RecordSupplierPayment=>{
            if role!=Role::Admin||a.page!=Page::Stock{return;}let Some(id)=a.inventory.supplier_payment_id else{return;};
            let Some(amount)=database::parse_price(&a.inventory.supplier_payment_amount)else{a.message="Montant du règlement invalide.".into();return;};
            match database::record_supplier_settlement(p,a.account.as_ref().unwrap(),id,amount,&a.inventory.supplier_payment_date,&a.inventory.supplier_payment_method,&a.inventory.supplier_payment_reference){
                Ok(())=>{a.inventory.supplier_payment_id=None;a.inventory.supplier_payment_amount.clear();a.inventory.supplier_payment_date.clear();a.inventory.supplier_payment_reference.clear();a.message="Règlement fournisseur enregistré ; le solde a été recalculé.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},Err(e)=>a.message=e,
            }
        },
        Message::RequestVoidSupplierSettlement(id)=>{if role==Role::Admin&&a.inventory.supplier_obligations.iter().any(|o|o.payments.iter().any(|p|p.id==id&&!p.voided)){a.inventory.supplier_void_payment=Some(id);a.inventory.supplier_void_obligation=None;a.inventory.supplier_void_reason.clear();}},
        Message::RequestVoidSupplierObligation(id)=>{if role==Role::Admin&&a.inventory.supplier_obligations.iter().any(|o|o.id==id&&!o.voided&&o.settled==0){a.inventory.supplier_void_obligation=Some(id);a.inventory.supplier_void_payment=None;a.inventory.supplier_void_reason.clear();}},
        Message::SupplierVoidReason(v)=>{if role==Role::Admin&&(a.inventory.supplier_void_payment.is_some()||a.inventory.supplier_void_obligation.is_some()){a.inventory.supplier_void_reason=v.chars().take(500).collect();}},
        Message::CancelSupplierVoid=>{if role==Role::Admin{a.inventory.supplier_void_payment=None;a.inventory.supplier_void_obligation=None;a.inventory.supplier_void_reason.clear();}},
        Message::ConfirmSupplierVoid=>{
            if role!=Role::Admin||a.page!=Page::Stock{return;}let Some(actor)=a.account.as_ref()else{return;};let result=if let Some(id)=a.inventory.supplier_void_payment{database::void_supplier_settlement(p,actor,id,&a.inventory.supplier_void_reason)}else if let Some(id)=a.inventory.supplier_void_obligation{database::void_supplier_obligation(p,actor,id,&a.inventory.supplier_void_reason)}else{return;};
            match result{Ok(())=>{a.inventory.supplier_void_payment=None;a.inventory.supplier_void_obligation=None;a.inventory.supplier_void_reason.clear();a.message="Correction fournisseur inscrite avec son motif ; le document source est conservé.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},Err(e)=>a.message=e}
        },
        Message::ToggleRecipe=>{
            if role!=Role::Admin||a.page!=Page::Stock{return;}
            if a.inventory.recipe.open{
                if a.inventory.recipe.dirty{a.message="Enregistrez ou utilisez Annuler les modifications.".into();return;}
                a.inventory.recipe=Default::default();
            }else{
                if a.inventory.create_item_open||a.inventory.scan_open{a.message="Fermez la réception ou création en cours.".into();return;}
                a.inventory.recipe=super::state::RecipeEditor{open:true,elements:"1".into(),..Default::default()};
            }
        },
        Message::CancelRecipe=>{if role==Role::Admin{a.inventory.recipe=Default::default();}},
        Message::RecipeKind(v)=>{let r=&mut a.inventory.recipe;if r.open&&!r.loaded{r.kind=v;}},
        Message::RecipeMaterial(v)=>{let r=&mut a.inventory.recipe;if r.open&&!r.loaded{r.material=v;}},
        Message::RecipeMethod(v)=>{let r=&mut a.inventory.recipe;if r.open&&!r.loaded{r.method=v;}},
        Message::LoadRecipe=>{
            let r=&mut a.inventory.recipe;if role!=Role::Admin||!r.open||r.loaded||r.kind.trim().is_empty()||r.material.trim().is_empty(){return;}
            r.kind=r.kind.trim().to_owned();r.material=r.material.trim().to_owned();r.method=r.method.trim().to_owned();
            match database::material_recipe(p,&r.kind,&r.material,&r.method){
                Ok(saved)=>{r.rows.clear();if let Some((id,lines))=saved{
                    let origins=match database::recipe_cad_sources(p,id){Ok(v)=>v,Err(e)=>{a.message=e.to_string();return;}};
                    r.revision=Some(id);r.rows=lines.into_iter().map(|x|super::state::RecipeRow{item:x.item,quantity:crate::validation::quantity_label(x.quantity),waste:format!("{}.{:02}",x.waste_bps/100,x.waste_bps%100),per_element:x.per_element,cad_mapping:origins.get(&(x.item,x.per_element)).copied()}).collect();
                }r.loaded=true;r.dirty=false;r.preview=None;},
                Err(e)=>a.message=e.to_string(),
            }
        },
        Message::RecipeCadQuery(v)=>{let r=&mut a.inventory.recipe;if role==Role::Admin&&r.loaded{r.cad_query=v.chars().take(256).collect();r.cad_candidates.clear();}},
        Message::RecipeCadSearch=>{
            let r=&mut a.inventory.recipe;if role!=Role::Admin||!r.loaded{return;}
            match database::cad_recipe_candidates(p,a.account.as_ref().unwrap(),&r.cad_query){Ok(rows)=>r.cad_candidates=rows,Err(e)=>{r.cad_candidates.clear();a.message=e;}}
        },
        Message::RecipeCadAdd(mapping)=>{
            let r=&mut a.inventory.recipe;if role!=Role::Admin||!r.loaded||r.rows.len()>=100{return;}
            let Some(candidate)=r.cad_candidates.iter().find(|c|c.mapping_id==mapping)else{return;};
            let item=candidate.item;
            match database::cad_recipe_candidate_valid(p,a.account.as_ref().unwrap(),mapping,item){
                Ok(true)=>{if a.inventory.stock.iter().any(|i|i.id==item)&&!r.rows.iter().any(|x|x.item==item&&!x.per_element){
                    r.rows.push(super::state::RecipeRow{item,quantity:String::new(),waste:"0".into(),per_element:false,cad_mapping:Some(mapping)});r.invalidate();
                }},
                Ok(false)=>{r.cad_candidates.clear();a.message="Correspondance indisponible : relancez la recherche.".into();},
                Err(e)=>a.message=e,
            }
        },
        Message::RecipeQuery(v)=>{let r=&mut a.inventory.recipe;if r.loaded{r.query=v;}},
        Message::RecipeAdd(item)=>{let r=&mut a.inventory.recipe;if r.loaded&&r.rows.len()<100&&a.inventory.stock.iter().any(|i|i.id==item)&&!r.rows.iter().any(|x|x.item==item&&!x.per_element){r.rows.push(super::state::RecipeRow{item,quantity:String::new(),waste:"0".into(),per_element:false,cad_mapping:None});r.query.clear();r.invalidate();}},
        Message::RecipeRemove(index)=>{let r=&mut a.inventory.recipe;if r.loaded&&index<r.rows.len(){r.rows.remove(index);r.invalidate();}},
        Message::RecipeQty(index,v)=>{let r=&mut a.inventory.recipe;if let Some(x)=r.rows.get_mut(index){x.quantity=v;r.invalidate();}},
        Message::RecipeWaste(index,v)=>{let r=&mut a.inventory.recipe;if let Some(x)=r.rows.get_mut(index){x.waste=v;r.invalidate();}},
        Message::RecipePerElement(index,v)=>{let r=&mut a.inventory.recipe;if let Some(x)=r.rows.get_mut(index){x.per_element=v;r.invalidate();}},
        Message::RecipeElements(v)=>{let r=&mut a.inventory.recipe;if r.loaded{r.elements=v;r.preview=None;}},
        Message::RecipePriceMargin(v)=>{let r=&mut a.inventory.recipe;if role==Role::Admin&&r.loaded&&r.preview.as_ref().is_some_and(|p|p.as_ref().is_ok_and(|(_,e)|e.total().is_some())){r.price_margin=v.chars().take(32).collect();}},
        Message::RecipePriceIncrement(v)=>{let r=&mut a.inventory.recipe;if role==Role::Admin&&r.loaded&&r.preview.as_ref().is_some_and(|p|p.as_ref().is_ok_and(|(_,e)|e.total().is_some())){r.price_increment=v.chars().take(32).collect();}},
        Message::PreviewRecipe=>{
            let r=&mut a.inventory.recipe;if !r.loaded{return;}
            r.preview=Some((||{let lines=r.lines()?;if lines.is_empty(){return Err("Ajoutez au moins une matière.".into());}for (item,_,mapping) in r.cad_sources(){if !database::cad_recipe_candidate_valid(p,a.account.as_ref().unwrap(),mapping,item)?{return Err("Correspondance CAO devenue indisponible.".into());}}let elements=r.elements.trim().parse::<i64>().map_err(|_|"Nombre d’éléments invalide.")?;database::preview_combined_recipe(p,&r.kind,&r.material,&r.method,elements,&lines)})());
        },
        Message::SaveRecipe=>{
            let r=&mut a.inventory.recipe;if role!=Role::Admin||!r.loaded||!r.dirty||r.rows.is_empty(){return;}
            let lines=match r.lines(){Ok(v)=>v,Err(e)=>{a.message=e;return;}};
            match database::save_material_recipe_reviewed(p,a.account.as_ref().unwrap(),&r.kind,&r.material,&r.method,&lines,&r.cad_sources(),r.revision,true){
                Ok(id)=>{r.revision=Some(id);r.dirty=false;r.preview=None;a.message=format!("Modèle enregistré — révision {id}.");},
                Err(e)=>a.message=e,
            }
        },
        Message::DisableRecipe=>{
            let r=&mut a.inventory.recipe;if role!=Role::Admin||!r.loaded||r.revision.is_none()||!r.rows.is_empty(){return;}
            match database::save_material_recipe_reviewed(p,a.account.as_ref().unwrap(),&r.kind,&r.material,&r.method,&[],&[],r.revision,true){
                Ok(id)=>{r.revision=Some(id);r.dirty=false;r.preview=None;a.message="Modèle désactivé ; historique conservé.".into();},
                Err(e)=>a.message=e,
            }
        },
        Message::StockFilter(f)=>{if a.page==Page::Stock{a.inventory.filter=f;a.list_extra=0;}},
        Message::ToggleStockCreate=>{if role==Role::Admin&&a.page==Page::Stock{let opening=!a.inventory.create_item_open;clear_scan(a);a.inventory.create_item_open=opening;a.inventory.stock_name.clear();a.inventory.stock_unit.clear();a.inventory.stock_threshold="0".into();a.inventory.initial_quantity.clear();a.inventory.initial_batch.clear();a.inventory.initial_expiry.clear();}},
        Message::CloseStockLot=>{if a.page==Page::Stock{a.inventory.stock_lot=None;a.inventory.movements.clear();a.inventory.lot_uses.clear();a.inventory.purchases.clear();a.inventory.lot_cost.clear();a.inventory.stock_quantity.clear();a.inventory.stock_reason.clear();a.inventory.stock_prosthesis.clear();}},
        Message::ToggleStockScan=>{
            if a.page!=Page::Stock||role!=Role::Admin{return;}
            let opening=!a.inventory.scan_open;a.inventory.create_item_open=false;clear_scan(a);a.inventory.scan_open=opening;
        },
        Message::StockScanCode(s)=>{if a.inventory.scan_open{clear_receipt_line(&mut a.inventory);a.inventory.scan_code=s;}},
        Message::LookupStockBarcode=>{
            if !a.inventory.scan_open||role!=Role::Admin{return;}
            a.inventory.online_job=None;a.inventory.online_result=None;a.inventory.online_source=None;
            match database::find_stock_barcode(p,&a.inventory.scan_code){
                Ok(found)=>{
                    clear_receipt_line(&mut a.inventory);
                    a.inventory.receipt_item=found.item_id;a.inventory.receipt_new=false;
                    a.inventory.receipt_manufacturer=a.inventory.stock.iter().find(|i|Some(i.id)==found.item_id).map(|i|i.manufacturer.clone()).unwrap_or_default();
                    if let Some(size)=found.package_quantity{a.inventory.receipt_packages=true;a.inventory.receipt_pack_size=crate::validation::quantity_label(size);a.inventory.receipt_pack_count="1".into();}
                    a.inventory.receipt_batch=found.gs1.as_ref().and_then(|g|g.batch.clone()).unwrap_or_default();
                    a.inventory.receipt_expiry=found.gs1.as_ref().and_then(|g|g.expiry.clone()).unwrap_or_default();
                    a.inventory.scan_match=Some(found);a.inventory.receipt_name.clear();a.inventory.receipt_unit.clear();a.inventory.receipt_threshold="0".into();a.inventory.receipt_quantity.clear();a.message.clear();
                },
                Err(e)=>a.message=e,
            }
        },
        Message::ReceiptItem(id)=>{
            if a.inventory.scan_match.as_ref().is_some_and(|m|m.item_id.is_none())&&(id.is_none()||a.inventory.stock.iter().any(|i|Some(i.id)==id)){
                a.inventory.online_source=None;a.inventory.product=Default::default();a.inventory.receipt_item=id;a.inventory.receipt_new=id.is_none();a.inventory.receipt_manufacturer=a.inventory.stock.iter().find(|i|Some(i.id)==id).map(|i|i.manufacturer.clone()).unwrap_or_default();
            }
        },
        Message::ProductTemplateQuery(v)=>{if role==Role::Admin&&(a.inventory.create_item_open||a.inventory.receipt_new){a.inventory.product.template_query=v;}},
        Message::StartStockTemplate(key)=>{
            if role!=Role::Admin||a.page!=Page::Stock||crate::product_templates::get(&key).is_none(){return;}
            clear_scan(a);
            a.inventory.create_item_open=true;
            a.inventory.product=Default::default();
            a.inventory.stock_name.clear();a.inventory.stock_unit.clear();a.inventory.stock_threshold="0".into();
            a.inventory.initial_quantity.clear();a.inventory.initial_batch.clear();a.inventory.initial_expiry.clear();
            let t=crate::product_templates::get(&key).unwrap();
            a.inventory.product.family=t.family.into();
            a.inventory.product.brand=t.brand.into();
            a.inventory.product.manufacturer=t.brand.into();
            a.inventory.product.line=t.name.into();
            a.inventory.product.template_key=Some(key);
            a.inventory.stock_name=t.name.into();
            a.message="Vérifiez la référence, l’unité et l’emballage avant de créer l’article. Aucun stock n’est ajouté automatiquement.".into();
        },
        Message::UseProductTemplate(key)=>{
            if role!=Role::Admin||!(a.inventory.create_item_open||a.inventory.receipt_new){return;}
            let Some(t)=crate::product_templates::get(&key) else{return;};
            let i=&mut a.inventory;let scan=i.receipt_new;
            if i.online_source.is_some()||!(if scan{&i.receipt_name}else{&i.stock_name}).trim().is_empty()||!i.product.brand.trim().is_empty()||!i.product.line.trim().is_empty()||!i.product.reference.trim().is_empty()||!i.product.attributes.is_empty(){a.message="Une identité est déjà saisie. Terminez-la ou recommencez avant de choisir un modèle.".into();return;}
            i.product.family=t.family.into();i.product.brand=t.brand.into();i.product.line=t.name.into();i.product.template_key=Some(key);
            if scan{i.receipt_name=t.name.into();i.receipt_unit.clear();}else{i.stock_name=t.name.into();i.stock_unit.clear();}
            a.message="Gamme proposée : complétez la référence et les caractéristiques de l’emballage.".into();
        },
        Message::ProductFamily(key)=>{if role==Role::Admin&&(a.inventory.create_item_open||a.inventory.receipt_new)&&database::family(&key).is_some(){if a.inventory.product.family!=key{a.inventory.product.template_key=None;}a.inventory.product.family=key;a.inventory.product.attributes.clear();a.inventory.stock_unit.clear();a.inventory.receipt_unit.clear();}},
        Message::ProductBrand(v)=>a.inventory.product.brand=v,Message::ProductLine(v)=>a.inventory.product.line=v,Message::ProductReference(v)=>a.inventory.product.reference=v,Message::ProductManufacturer(v)=>a.inventory.product.manufacturer=v,
        Message::ProductAttribute(key,value)=>{if database::family(&a.inventory.product.family).is_some_and(|f|f.attributes.iter().any(|x|x.key==key)){a.inventory.product.attributes.insert(key,value);}},
        Message::ReceiptName(s)=>a.inventory.receipt_name=s,Message::ReceiptUnit(s)=>a.inventory.receipt_unit=s,Message::ReceiptThreshold(s)=>a.inventory.receipt_threshold=s,
        Message::ReceiptBatch(s)=>a.inventory.receipt_batch=s,Message::ReceiptExpiry(s)=>a.inventory.receipt_expiry=s,Message::ReceiptQuantity(s)=>a.inventory.receipt_quantity=s,
        Message::ReceiptSupplier(s)=>a.inventory.receipt_supplier=s,
        Message::ReceiptManufacturer(s)=>a.inventory.receipt_manufacturer=s,
        Message::ReceiptPackSize(s)=>a.inventory.receipt_pack_size=s,
        Message::ReceiptPackCount(s)=>a.inventory.receipt_pack_count=s,
        Message::ReceiptPurchaseTotal(s)=>a.inventory.receipt_purchase_total=s,
        Message::ReceiptDeliveryReference(s)=>a.inventory.receipt_delivery_reference=s.chars().take(160).collect(),
        Message::ReceiptSupplierInvoiceReference(s)=>a.inventory.receipt_supplier_invoice_reference=s.chars().take(160).collect(),
        Message::ReceiptReceivedOn(s)=>a.inventory.receipt_received_on=s.chars().take(10).collect(),
        Message::ReceiptPackages(v)=>a.inventory.receipt_packages=v,
        Message::ConfirmStockReceipt=>{
            if role!=Role::Admin||!a.inventory.scan_open{return;}
            let Some(found)=a.inventory.scan_match.as_ref() else{return;};
            if let Some(gs)=&found.gs1{
                if gs.batch.as_ref().is_some_and(|b|b!=a.inventory.receipt_batch.trim())||gs.expiry.as_ref().is_some_and(|d|d!=a.inventory.receipt_expiry.trim()){
                    a.message="Le lot et la date doivent correspondre au code GS1. Scannez de nouveau en cas d’erreur.".into();return;
                }
            }
            let package=if a.inventory.receipt_packages{
                match (quantity(&a.inventory.receipt_pack_size),a.inventory.receipt_pack_count.trim().parse::<i64>().ok()){
                    (Some(size),Some(count)) if database::package_total(size,count).is_some()=>Some((size,count)),
                    _=>{a.message="Conditionnement ou nombre de colis invalide.".into();return;}
                }
            }else{None};
            let n=if let Some((size,count))=package{database::package_total(size,count)}else{quantity(&a.inventory.receipt_quantity)};
            let Some(n)=n.filter(|n|*n>0) else{a.message="Quantité positive obligatoire.".into();return;};
            let total=if a.inventory.receipt_purchase_total.trim().is_empty(){None}else{
                match database::parse_price(&a.inventory.receipt_purchase_total){Some(t)=>Some(t),None=>{a.message="Coût d’achat invalide.".into();return;}}
            };
            let attrs=if a.inventory.receipt_new{match a.inventory.product.values(){Ok(v)=>v,Err(e)=>{a.message=e;return;}}}else{vec![]};
            let item=if let Some(id)=a.inventory.receipt_item{database::ReceiptItem::Existing(id)}else if a.inventory.receipt_new{
                let Some(threshold)=quantity(&a.inventory.receipt_threshold) else{a.message="Seuil invalide.".into();return;};
                database::ReceiptItem::Structured{draft:database::ProductDraft{family:&a.inventory.product.family,name:&a.inventory.receipt_name,manufacturer:&a.inventory.receipt_manufacturer,brand:&a.inventory.product.brand,line:&a.inventory.product.line,reference:&a.inventory.product.reference,attributes:&attrs},unit:&a.inventory.receipt_unit,threshold,source:a.inventory.online_source.as_ref(),template:a.inventory.product.template_key.as_deref()}
            }else{return;};
            let result=database::receive_stock_purchase(p,a.account.as_ref().unwrap(),database::StockReceipt{code:&found.code,item,batch:&a.inventory.receipt_batch,expiry:&a.inventory.receipt_expiry,quantity:n},database::PurchaseDetails{supplier:&a.inventory.receipt_supplier,manufacturer:&a.inventory.receipt_manufacturer,package,total,delivery_reference:&a.inventory.receipt_delivery_reference,supplier_invoice_reference:&a.inventory.receipt_supplier_invoice_reference,received_on:&a.inventory.receipt_received_on});
            match result{Ok((item,lot))=>{let i=&mut a.inventory;clear_receipt_line(i);i.scan_code.clear();i.scan_open=true;i.stock_item=Some(item);i.stock_lot=Some(lot);a.message="Ligne reçue. Scannez l’article suivant ou terminez la réception. Les références du document restent renseignées.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},Err(e)=>a.message=e}
        },
        Message::AddStockItem=>{
            if role!=Role::Admin||!a.inventory.create_item_open{return;}
            let Some(threshold)=quantity(&a.inventory.stock_threshold) else{a.message="Seuil invalide.".into();return;};
            let initial=if a.inventory.initial_quantity.trim().is_empty(){None}else{
                let Some(n)=quantity(&a.inventory.initial_quantity).filter(|n|*n>0) else{a.message="La quantité initiale doit être positive.".into();return;};
                if a.inventory.initial_batch.trim().is_empty()||!date_valid(&a.inventory.initial_expiry){a.message="Renseignez le lot et vérifiez la date d’expiration.".into();return;}
                Some((n,a.inventory.initial_batch.as_str(),a.inventory.initial_expiry.as_str()))
            };
            let attrs=match a.inventory.product.values(){Ok(v)=>v,Err(e)=>{a.message=e;return;}};
            let d=database::ProductDraft{family:&a.inventory.product.family,name:&a.inventory.stock_name,manufacturer:&a.inventory.product.manufacturer,brand:&a.inventory.product.brand,line:&a.inventory.product.line,reference:&a.inventory.product.reference,attributes:&attrs};
            match database::create_structured_stock_with_initial(p,a.account.as_ref().unwrap(),&d,&a.inventory.stock_unit,threshold,a.inventory.product.template_key.as_deref(),initial){Ok(id)=>{a.inventory.create_item_open=false;a.inventory.product=Default::default();a.inventory.stock_name.clear();a.inventory.stock_unit.clear();a.inventory.initial_quantity.clear();a.inventory.initial_batch.clear();a.inventory.initial_expiry.clear();a.inventory.stock_item=Some(id);a.inventory.stock_lot=None;a.message="Article et inventaire initial enregistrés.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=e}
        },
        Message::InitialStockQuantity(s)=>a.inventory.initial_quantity=s,
        Message::InitialStockBatch(s)=>a.inventory.initial_batch=s,
        Message::InitialStockExpiry(s)=>a.inventory.initial_expiry=s,
        Message::StockName(s)=>a.inventory.stock_name=s, Message::StockUnit(s)=>a.inventory.stock_unit=s, Message::StockThreshold(s)=>a.inventory.stock_threshold=s,
        Message::LotBatch(s)=>a.inventory.lot_batch=s, Message::LotExpiry(s)=>a.inventory.lot_expiry=s, Message::StockQuantity(s)=>a.inventory.stock_quantity=s, Message::StockReason(s)=>a.inventory.stock_reason=s, Message::StockProsthesis(s)=>a.inventory.stock_prosthesis=s,
        Message::CloseStockDetail=>{if a.page==Page::Stock{a.inventory.stock_item=None;a.inventory.stock_lot=None;a.inventory.lots.clear();a.inventory.movements.clear();a.inventory.lot_uses.clear();a.inventory.purchases.clear();a.inventory.lot_batch.clear();a.inventory.lot_expiry.clear();a.inventory.lot_cost.clear();a.inventory.stock_quantity.clear();a.inventory.stock_reason.clear();a.inventory.stock_prosthesis.clear();}},
        Message::SelectStockItem(id)=>{if a.page!=Page::Stock||!a.inventory.stock.iter().any(|i|i.id==id){return;}a.inventory.lot_batch.clear();a.inventory.lot_expiry.clear();a.inventory.lot_cost.clear();a.inventory.stock_quantity.clear();a.inventory.stock_reason.clear();a.inventory.stock_prosthesis.clear();a.inventory.stock_item=Some(id);a.inventory.stock_lot=None;if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::SelectStockLot(id)=>{if a.page!=Page::Stock||!a.inventory.lots.iter().any(|l|l.id==id){return;}a.inventory.lot_cost.clear();a.inventory.stock_lot=Some(id);a.inventory.stock_quantity.clear();a.inventory.stock_reason.clear();a.inventory.stock_prosthesis.clear();if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::LotCost(s)=>a.inventory.lot_cost=s,
        Message::SaveLotCost=>{if a.page!=Page::Stock||role!=Role::Admin{return;}if let (Some(lot),Some(rate))=(a.inventory.stock_lot,database::parse_price(&a.inventory.lot_cost)){match database::set_lot_cost(p,lot,rate,&a.account.as_ref().unwrap().username){Ok(())=>{a.inventory.lot_cost.clear();a.message="Coût du lot enregistré.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=e.to_string()}}else{a.message="Saisir un coût unitaire valide.".into();}},
        action=>{
            let result=match &action{
                 Message::AddStockLot if a.inventory.stock_item.is_some() && date_valid(a.inventory.lot_expiry.trim())=>database::add_stock_lot(p,a.inventory.stock_item.unwrap(),&a.inventory.lot_batch,&a.inventory.lot_expiry),
                Message::MoveStock(inbound) if a.inventory.stock_lot.is_some() && quantity(&a.inventory.stock_quantity).is_some() && (a.inventory.stock_prosthesis.trim().is_empty() || a.inventory.stock_prosthesis.trim().parse::<i64>().is_ok())=>{
                    if !*inbound&&a.inventory.lots.iter().any(|l|Some(l.id)==a.inventory.stock_lot&&l.expired)&&!a.inventory.stock_prosthesis.trim().is_empty(){a.message="Un lot expiré ne peut pas être affecté à une prothèse. Laissez ce champ vide pour consigner sa perte.".into();return;}
                    let n=quantity(&a.inventory.stock_quantity).unwrap();
                    database::move_stock(p,a.inventory.stock_lot.unwrap(),if *inbound{n}else{-n},&a.inventory.stock_reason,a.inventory.stock_prosthesis.trim().parse().ok())
                },
                _=>{a.message="Vérifiez les champs obligatoires et la date.".into();return;}
            };
            super::mutation::finish(a,p,&action,result,|a|{match &action{Message::AddStockItem=>{a.inventory.create_item_open=false;a.inventory.stock_name.clear();a.inventory.stock_unit.clear();a.inventory.stock_threshold.clear();},Message::AddStockLot=>{a.inventory.lot_batch.clear();a.inventory.lot_expiry.clear();},Message::MoveStock(_)=>{a.inventory.stock_quantity.clear();a.inventory.stock_reason.clear();a.inventory.stock_prosthesis.clear();},_=>{}}});
        }
    }
}
