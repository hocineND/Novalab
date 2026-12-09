//! Shared financial draft helpers.
use crate::database;
use super::{App,Message,Page,refresh};
use super::navigation::{can_leave_editor,leave_workspace};
use super::pdf::{show_pdf,invoice_preview_path};
use crate::invoice_pdf;
use std::path::PathBuf;

pub(super) fn payment_target(a:&App)->Option<database::PaymentTarget>{
    match (a.billing.payment_customer,a.billing.invoice_id){
        (Some(id),None)=>Some(database::PaymentTarget::Customer(id)),
        (None,Some(id))=>Some(database::PaymentTarget::Invoice(id)),
        _=>None
    }
}
pub(super) fn price_input(v:Option<i64>)->String{v.map(|n|format!("{}.{:02}",n/100,n%100)).unwrap_or_default()}
pub(super) fn clear_tariff(a:&mut App){a.catalog.rule_target=None;a.catalog.rule_draft.clear();a.catalog.rule_reason.clear();a.catalog.tariff_form=false;a.catalog.tariff_reason.clear();a.catalog.tariff_edit=None;a.catalog.cat_kind.clear();a.catalog.cat_material.clear();a.catalog.cat_price.clear();a.catalog.tariff_per_element=false;a.catalog.tariff_material_cost.clear();a.catalog.tariff_labour_cost.clear();a.catalog.tariff_fixed_cost.clear();}


// Called only after the central session, role and workspace checks.
pub(super) fn handle_billing(a:&mut App,msg:Message){
    let Some(db)=a.path.clone() else{return;};
    let p=db.as_path();
    match msg{
        Message::ExportInvoice(id)=>{
            if !matches!(a.page,Page::Orders|Page::Invoices|Page::Payments)||!a.billing.invoices.iter().any(|i|i.id==id){return;}
            let result=(||->Result<PathBuf,String>{
                let p=a.path.as_ref().ok_or("Base indisponible")?;
                let invoice=database::load_invoices(p).map_err(|e|e.to_string())?.into_iter().find(|i|i.id==id).ok_or("Facture introuvable")?;
                let lines=database::invoice_document(p,id).map_err(|e|e.to_string())?;
                let base=p.parent().and_then(|p|p.parent()).ok_or("Dossier Novalab introuvable")?;
                invoice_pdf::export(&base.join("exports"),&invoice,&lines).map_err(|e|e.to_string())
            })();
            a.message=match result{Ok(path)=>{let status=format!("PDF enregistré : {}",path.display());show_pdf(a,path);status},Err(e)=>format!("Export impossible : {e}")};
        },
        Message::CloseBillingDetail=>{
            if matches!(a.page,Page::Invoices|Page::Payments){a.billing.invoice_id=None;a.billing.payment_customer=None;a.billing.payment_amount.clear();a.billing.payment_preview.clear();a.billing.payment_reference.clear();a.documents.pdf=None;}
        },
        Message::PayInvoice(id)=>{
            if a.page!=Page::Invoices||!a.billing.invoices.iter().any(|i|i.id==id&&i.paid<i.total){return;}
            if !can_leave_editor(a){return;}leave_workspace(a);a.page=Page::Payments;a.billing.invoice_id=Some(id);
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::InvoiceTab(tab)=>{
            if a.page==Page::Invoices&&tab<=3{a.billing.invoice_tab=tab;a.billing.invoice_id=None;a.billing.invoice_order=None;a.billing.invoice_selection.clear();a.billing.invoice_discount.clear();a.billing.invoice_number.clear();a.documents.pdf=None;}
        },
        Message::OpenCustomerAccount(id)=>{
            if a.page!=Page::Dentists||!a.billing.customer_balances.iter().any(|b|b.dentist_id==id){return;}
            if !can_leave_editor(a){return;}leave_workspace(a);a.page=Page::Payments;a.billing.payment_customer=Some(id);
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::SelectPaymentCustomer(id)=>{
            if a.page==Page::Payments&&(!a.billing.payment_amount.trim().is_empty()||!a.billing.payment_preview.is_empty()||!a.billing.payment_reference.trim().is_empty()){a.message="Fermez le règlement en cours avant de changer de compte.".into();return;}
            if a.page==Page::Payments&&a.billing.customer_balances.iter().any(|b|b.dentist_id==id){a.billing.payment_customer=Some(id);a.billing.invoice_id=None;a.billing.payment_amount.clear();a.billing.payment_preview.clear();a.billing.payment_reference.clear();a.billing.payment_method="Espèces".into();}
        },
        Message::FinanceTab(tab)=>{if a.page==Page::Statistics&&tab<=2{a.finance_tab=tab;a.profit_dentist=None;a.profit_order=None;}},
        Message::ProfitDentist(id)=>{a.profit_dentist=if a.profit_dentist==Some(id){None}else{Some(id)};a.profit_order=None;},
        Message::ProfitOrder(id)=>{a.profit_order=if a.profit_order==Some(id){None}else{Some(id)};},
        Message::InvoiceDiscount(v)=>a.billing.invoice_discount=v,
        Message::PreviewCustomerPayment=>{
            if a.page!=Page::Payments{return;}
            a.billing.payment_preview.clear();
            if let (Some(target),Some(amount))=(payment_target(a),database::parse_price(&a.billing.payment_amount)){
                match database::preview_payment(p,target,amount){Ok(v)=>a.billing.payment_preview=v,Err(e)=>a.message=format!("Répartition impossible : {e}")}
            }
        },
        Message::RecordCustomerPayment=>{
            if a.page!=Page::Payments{return;}
            let (Some(target),Some(amount))=(payment_target(a),database::parse_price(&a.billing.payment_amount))else{a.message="Sélectionner un compte ou une facture et saisir un montant valide.".into();return;};
            if a.billing.payment_preview.is_empty(){a.message="Vérifier le règlement avant confirmation.".into();return;}
            match database::record_payment_checked(p,target,amount,&a.billing.payment_method,&a.billing.payment_reference,&a.account.as_ref().unwrap().username,&a.billing.payment_preview){
                Ok(())=>{a.billing.payment_amount.clear();a.billing.payment_preview.clear();a.billing.payment_reference.clear();a.message="Règlement enregistré.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},
                Err(e)=>{a.billing.payment_preview.clear();a.message=format!("Règlement refusé : vérifier de nouveau la répartition. {e}");}
            }
        },
        Message::InvoiceOrder(id)=>{
            if a.page==Page::Invoices&&a.billing.invoice_candidates.iter().any(|c|c.order==id){
                a.billing.invoice_order=Some(id);a.billing.invoice_id=None;
            }
        },
        Message::ToggleInvoiceOrder(id)=>{
            if a.page!=Page::Invoices{return;}
            if a.billing.invoice_selection.contains(&id){a.billing.invoice_selection.retain(|v|*v!=id);a.billing.invoice_discount.clear();return;}
            let Some(c)=a.billing.invoice_candidates.iter().find(|c|c.order==id&&c.blocker.is_none())else{return;};
            if a.billing.invoice_selection.len()>=100{a.message="Maximum 100 commandes par facture.".into();return;}
            if a.billing.invoice_selection.iter().any(|id|!a.billing.invoice_candidates.iter().any(|v|v.order==*id&&v.dentist==c.dentist&&v.blocker.is_none())){a.message="Sélectionner uniquement les commandes du même dentiste.".into();return;}
            a.billing.invoice_selection.push(id);a.billing.invoice_discount.clear();a.billing.invoice_order=None;a.billing.invoice_id=None;
        },
        Message::SelectInvoiceDentist(id)=>{
            if a.page!=Page::Invoices{return;}
            let selected:Vec<i64>=a.billing.invoice_candidates.iter().filter(|c|c.dentist==id&&c.blocker.is_none()).map(|c|c.order).collect();
            if selected.len()>100{a.message="Plus de 100 commandes : sélectionner manuellement.".into();return;}
            a.billing.invoice_selection=selected;a.billing.invoice_discount.clear();a.billing.invoice_order=None;a.billing.invoice_id=None;
        },
        Message::ClearInvoiceSelection=>{
            a.billing.invoice_selection.clear();a.billing.invoice_discount.clear();a.billing.invoice_order=None;a.billing.invoice_number.clear();
        },
        Message::IssueInvoice=>{
            if a.page!=Page::Invoices{return;}
            let ids=a.billing.invoice_selection.clone();
            if ids.is_empty(){a.message="Sélectionner les commandes à facturer.".into();return;}
            let drafts:Option<Vec<_>>=ids.iter().map(|id|a.billing.invoice_candidates.iter().find(|c|c.order==*id).cloned()).collect();
            let Some(drafts)=drafts else{a.message="Sélection périmée : actualiser.".into();return;};
            let discount=if a.billing.invoice_discount.trim().is_empty(){Some(0)}else{database::parse_price(&a.billing.invoice_discount)};
            let Some(discount)=discount else{a.message="Remise invalide.".into();return;};
            match database::issue_discounted_invoice_group(p,&ids,&a.billing.invoice_number,Some(&drafts),discount){
                Ok(number)=>{a.billing.invoice_selection.clear();a.billing.invoice_discount.clear();a.billing.invoice_order=None;a.billing.invoice_number.clear();a.message=format!("Facture {number} créée.");if let Err(e)=database::audit(p,&a.account.as_ref().unwrap().username,"Facture créée",&number){a.message.push_str(&format!(" | Journal : {e}"));}if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}else if let Some(i)=a.billing.invoices.iter().find(|i|i.number==number){a.billing.invoice_tab=1;a.billing.invoice_id=Some(i.id);if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}}},
                Err(e)=>a.message=format!("Facturation impossible : {e}")
            }
        },
        Message::InvoiceNumber(s)=>a.billing.invoice_number=s,
        Message::OpenInvoice(id)=>{if a.page==Page::Payments&&(!a.billing.payment_amount.trim().is_empty()||!a.billing.payment_preview.is_empty()||!a.billing.payment_reference.trim().is_empty()){a.message="Fermez le règlement en cours avant de changer de facture.".into();return;}if !matches!(a.page,Page::Invoices|Page::Payments|Page::Orders)||!a.billing.invoices.iter().any(|i|i.id==id){return;}let follow=a.page==Page::Invoices&&a.documents.pdf.is_some()&&a.billing.invoice_id!=Some(id);a.billing.invoice_selection.clear();a.billing.invoice_discount.clear();a.billing.invoice_order=None;a.billing.invoice_number.clear();a.billing.invoice_id=Some(id);a.billing.payment_customer=None;a.billing.payment_amount.clear();a.billing.payment_preview.clear();a.billing.payment_reference.clear();a.billing.payment_method="Espèces".into();if let Err(e)=refresh(a){a.message=e.to_string();}else if follow{let result=a.path.as_ref().ok_or_else(||"Base indisponible.".to_owned()).and_then(|p|invoice_preview_path(p,id));match result{Ok(path)=>show_pdf(a,path),Err(e)=>{a.documents.pdf=None;a.message=format!("Aperçu impossible : {e}");}}}},
        Message::PaymentAmount(s)=>{a.billing.payment_amount=s;a.billing.payment_preview.clear();}, Message::PaymentMethod(s)=>{a.billing.payment_method=s;a.billing.payment_preview.clear();}, Message::PaymentReference(s)=>{a.billing.payment_reference=s;a.billing.payment_preview.clear();},
        _=>unreachable!("non-billing event routed to billing handler"),
    }
}
