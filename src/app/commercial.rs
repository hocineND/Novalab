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
pub(super) fn receipt_dirty(a:&App)->bool{
    !a.billing.payment_amount.trim().is_empty()||!a.billing.payment_reference.trim().is_empty()||a.billing.receipt_plan.is_some()||a.billing.refund_plan.is_some()||!a.billing.refund_reason.trim().is_empty()||a.billing.transaction.evidence.is_some()||a.billing.cheque_registration.is_some()||!a.billing.cheque_action.is_empty()
}
pub(super) fn clear_receipt(a:&mut App){
    a.billing.payment_amount.clear();a.billing.payment_preview.clear();a.billing.payment_reference.clear();
    a.billing.receipt_plan=None;a.billing.receipt_choices.clear();a.billing.receipt_selection.clear();
    a.billing.receipt_advance=false;a.billing.receipt_error.clear();a.billing.receipt_success.clear();a.billing.receipt_completed=None;a.billing.receipt_discard=false;a.billing.use_credit=false;a.billing.credit_available=0;a.billing.credit_plan=None;a.billing.credit_completed=false;a.billing.refund_mode=false;a.billing.refund_reason.clear();a.billing.refund_plan=None;a.billing.refund_completed=None;a.billing.refunds.clear();a.billing.transaction=Default::default();a.billing.completed_transaction_id=None;a.billing.cheque_draft=Default::default();a.billing.cheque_registration=None;a.billing.cheque_registered=None;a.billing.cheque_selected=None;a.billing.cheque_action.clear();a.billing.cheque_reason.clear();a.billing.cheque_date.clear();
}
fn invalidate_receipt(a:&mut App){
    a.billing.payment_preview.clear();a.billing.receipt_plan=None;a.billing.credit_plan=None;a.billing.refund_plan=None;a.billing.cheque_registration=None;a.billing.receipt_advance=false;a.billing.receipt_error.clear();a.billing.receipt_success.clear();
}
fn load_receipt_choices(a:&mut App,p:&std::path::Path){
    a.billing.receipt_choices.clear();a.billing.receipt_selection.clear();a.billing.credit_available=0;a.billing.refunds.clear();
    if a.billing.transaction.date.is_empty(){a.billing.transaction.date=database::transaction_today(p).unwrap_or_default();}
    if let Some(target)=payment_target(a){
        // Resolve ownership from the database, never from a matching display name.
        if let Ok(plan)=database::preview_receipt(p,target,1,None){
            a.billing.credit_available=a.billing.customer_balances.iter().find(|b|b.dentist_id==plan.dentist).map_or(0,|b|b.advance);
            if matches!(target,database::PaymentTarget::Customer(_)){match database::advance_refunds(p,plan.dentist){Ok(rows)=>a.billing.refunds=rows,Err(e)=>a.billing.receipt_error=format!("Historique des remboursements indisponible : {e}")}}
        }
        match database::receipt_invoices(p,target){
            Ok(choices)=>{a.billing.receipt_selection=choices.iter().map(|r|r.invoice).collect();a.billing.receipt_choices=choices;},
            Err(e)=>a.billing.receipt_error=format!("Factures indisponibles : {e}")
        }
    }
}
pub(super) fn price_input(v:Option<i64>)->String{v.map(|n|format!("{}.{:02}",n/100,n%100)).unwrap_or_default()}
pub(super) fn clear_tariff(a:&mut App){a.catalog.rule_target=None;a.catalog.rule_draft.clear();a.catalog.rule_reason.clear();a.catalog.tariff_form=false;a.catalog.tariff_reason.clear();a.catalog.tariff_edit=None;a.catalog.cat_kind.clear();a.catalog.cat_material.clear();a.catalog.cat_price.clear();a.catalog.tariff_per_element=false;a.catalog.tariff_material_cost.clear();a.catalog.tariff_labour_cost.clear();a.catalog.tariff_fixed_cost.clear();}


// Called only after the central session, role and workspace checks.
pub(super) fn handle_billing(a:&mut App,msg:Message){
    let Some(db)=a.path.clone() else{return;};
    let p=db.as_path();
    if a.billing.receipt_discard&&!matches!(&msg,Message::PaymentKeep|Message::PaymentDiscard){return;}
    if (a.billing.receipt_completed.is_some()||a.billing.refund_completed.is_some())&&matches!(&msg,Message::PaymentAmount(_)|Message::PaymentMethod(_)|Message::PaymentReference(_)|Message::PaymentDate(_)|Message::PaymentEvidenceChoose|Message::PaymentEvidenceRemove|Message::PaymentSelectInvoice(_)|Message::PaymentAllowAdvance(_)|Message::PreviewCustomerPayment|Message::RecordCustomerPayment|Message::PaymentBack|Message::PaymentUseCredit(_)|Message::PaymentCreditMax|Message::PaymentRefundMode|Message::PaymentRefundReason(_)|Message::PaymentToCustomer){return;}
    match msg{
        Message::ExportWorkStatement=>{
            if a.page!=Page::Invoices||a.billing.invoice_selection.is_empty(){return;}
            let selected:Option<Vec<_>>=a.billing.invoice_selection.iter().map(|id|a.billing.invoice_candidates.iter().find(|c|c.order==*id)).collect();
            let Some(selected)=selected else{a.message="Sélection périmée : actualisez la facturation.".into();return;};
            let Some(first)=selected.first()else{return;};
            if selected.iter().any(|c|c.blocker.is_some()||c.dentist!=first.dentist||c.total.is_none()||c.lines.iter().any(|l|l.amount.is_none())){a.message="Le relevé exige des commandes livrées du même dentiste avec des montants disponibles.".into();return;}
            let lines:Vec<_>=selected.iter().flat_map(|c|c.lines.iter().map(move|l|crate::work_statement_pdf::WorkLine{order:c.reference.clone(),description:l.description.clone(),amount:l.amount.unwrap_or(0),provisional:l.provisional})).collect();
            let result=(||->Result<PathBuf,String>{
                let db=a.path.as_ref().ok_or("Base indisponible")?;let root=db.parent().and_then(|p|p.parent()).ok_or("Dossier Novalab introuvable")?;
                let date=database::transaction_today(db).map_err(|e|e.to_string())?;
                crate::work_statement_pdf::export(&root.join("exports"),first.dentist,&first.client,&date,&lines).map_err(|e|e.to_string())
            })();
            a.message=match result{Ok(path)=>{let status=format!("Relevé de travaux créé — document interne non fiscal : {}",path.display());show_pdf(a,path);status},Err(e)=>format!("Relevé impossible : {e}")};
        },
        Message::ChequeInstitution(s)=>{a.billing.cheque_draft.institution=s;invalidate_receipt(a);},
        Message::ChequeSeries(s)=>{a.billing.cheque_draft.series=s;invalidate_receipt(a);},
        Message::ChequeHolder(s)=>{a.billing.cheque_draft.holder=s;invalidate_receipt(a);},
        Message::ChequeIssued(s)=>{a.billing.cheque_draft.issued_on=s;invalidate_receipt(a);},
        Message::ChequeOpen(id)=>{
            if !matches!(a.page,Page::Home|Page::Payments)||!can_leave_editor(a){return;}
            if !database::cheques(p).is_ok_and(|rows|rows.iter().any(|q|q.id==id)){return;}
            leave_workspace(a);a.page=Page::Payments;a.billing.cheque_selected=Some(id);
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::ChequeClose=>{if receipt_dirty(a){a.billing.receipt_discard=true;}else{clear_receipt(a);a.billing.payment_customer=None;a.billing.invoice_id=None;}},
        Message::ChequeAction(action)=>{
            let Some(q)=a.billing.cheques.iter().find(|q|Some(q.id)==a.billing.cheque_selected).cloned()else{return;};
            if !matches!((q.state.as_str(),action.as_str()),("received","deposited")|("deposited","rejected")|("deposited","cleared")){return;}
            a.billing.cheque_action=action;a.billing.cheque_reason.clear();a.billing.cheque_date=database::transaction_today(p).unwrap_or_default();
            if a.billing.cheque_action=="cleared"{
                a.billing.payment_customer=Some(q.dentist);a.billing.invoice_id=None;a.billing.payment_amount=price_input(Some(q.amount));a.billing.payment_method="Chèque".into();a.billing.transaction.date=a.billing.cheque_date.clone();load_receipt_choices(a,p);
            }
        },
        Message::ChequeDate(s)=>{a.billing.cheque_date=s.clone();a.billing.transaction.date=s;invalidate_receipt(a);},
        Message::ChequeReason(s)=>a.billing.cheque_reason=s,
        Message::ChequeConfirm=>{
            let Some(id)=a.billing.cheque_selected else{return;};
            if !matches!(a.billing.cheque_action.as_str(),"deposited"|"rejected"){return;}
            match database::advance_cheque(p,id,&a.billing.cheque_action,&a.billing.cheque_date,&a.billing.cheque_reason,&a.account.as_ref().unwrap().username){
                Ok(())=>{a.billing.cheque_action.clear();a.billing.cheque_reason.clear();a.billing.receipt_error.clear();if let Err(e)=refresh(a){a.billing.receipt_error=e.to_string();}},
                Err(_)=>a.billing.receipt_error="Transition impossible. Vérifiez la date, l’état et le motif.".into()
            }
        },
        Message::ExportStatement(id)=>{
            if a.page!=Page::Payments||a.documents.pdf_io_job.is_some()||receipt_dirty(a)||!a.billing.customer_balances.iter().any(|b|b.dentist_id==id){return;}
            let result=(||->Result<PathBuf,String>{
                let doc=database::customer_statement(p,id).map_err(|e|e.to_string())?;
                let base=p.parent().and_then(|p|p.parent()).ok_or("Dossier Novalab introuvable")?;
                invoice_pdf::export_statement(&base.join("exports"),&doc).map_err(|e|e.to_string())
            })();
            a.message=match result{Ok(path)=>{show_pdf(a,path);"Relevé de travaux créé.".into()},Err(e)=>format!("Export impossible : {e}")};
        },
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
            if matches!(a.page,Page::Invoices|Page::Payments){if a.page==Page::Payments&&(!a.billing.payment_amount.trim().is_empty()||!a.billing.payment_reference.trim().is_empty()||a.billing.receipt_plan.is_some()){a.billing.receipt_discard=true;return;}a.billing.invoice_id=None;a.billing.payment_customer=None;clear_receipt(a);a.documents.pdf=None;}
        },
        Message::PayInvoice(id)=>{
            if a.page!=Page::Invoices||!a.billing.invoices.iter().any(|i|i.id==id&&i.paid<i.total){return;}
            if !can_leave_editor(a){return;}leave_workspace(a);a.page=Page::Payments;a.billing.invoice_id=Some(id);
            if let Err(e)=refresh(a){a.message=e.to_string();}else{load_receipt_choices(a,p);}
        },
        Message::InvoiceTab(tab)=>{
            if a.page==Page::Invoices&&tab<=3{a.billing.invoice_tab=tab;a.list_extra=0;a.billing.invoice_id=None;a.billing.invoice_order=None;a.billing.invoice_selection.clear();a.billing.invoice_discount.clear();a.billing.invoice_number.clear();a.documents.pdf=None;}
        },
        Message::OpenCustomerAccount(id)=>{
            if a.page!=Page::Dentists||!a.billing.customer_balances.iter().any(|b|b.dentist_id==id){return;}
            if !can_leave_editor(a){return;}leave_workspace(a);a.page=Page::Payments;a.billing.payment_customer=Some(id);
            if let Err(e)=refresh(a){a.message=e.to_string();}else{load_receipt_choices(a,p);}
        },
        Message::SelectPaymentCustomer(id)=>{
            if a.page==Page::Payments&&(!a.billing.payment_amount.trim().is_empty()||!a.billing.payment_preview.is_empty()||!a.billing.payment_reference.trim().is_empty()){a.billing.receipt_error="Annulez ou confirmez le règlement en cours avant de changer de compte.".into();return;}
            if a.page==Page::Payments&&a.billing.customer_balances.iter().any(|b|b.dentist_id==id){a.billing.payment_customer=Some(id);a.billing.invoice_id=None;clear_receipt(a);a.billing.payment_method="Espèces".into();load_receipt_choices(a,p);}
        },
        Message::FinanceTab(tab)=>{if a.page==Page::Statistics&&tab<=3{a.finance_tab=tab;a.profit_dentist=None;a.profit_order=None;}},
        Message::ProfitDentist(id)=>{a.profit_dentist=if a.profit_dentist==Some(id){None}else{Some(id)};a.profit_order=None;},
        Message::ProfitOrder(id)=>{a.profit_order=if a.profit_order==Some(id){None}else{Some(id)};},
        Message::InvoiceDiscount(v)=>a.billing.invoice_discount=v,
        Message::PaymentSelectInvoice(id)=>{
            if a.billing.payment_customer.is_some()&&a.billing.receipt_choices.iter().any(|r|r.invoice==id){
                if a.billing.receipt_selection.contains(&id){a.billing.receipt_selection.retain(|v|*v!=id);}else{a.billing.receipt_selection.push(id);}
                invalidate_receipt(a);
            }
        },
        Message::PaymentRefundMode=>{
            if a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin)&&a.billing.payment_customer.is_some()&&a.billing.credit_available>0&&!receipt_dirty(a){
                a.billing.refund_mode=true;a.billing.use_credit=false;a.billing.payment_method="Espèces".into();invalidate_receipt(a);
            }
        },
        Message::PaymentRefundReason(s)=>{if a.billing.refund_mode{a.billing.refund_reason=s;invalidate_receipt(a);}},
        Message::PaymentUseCredit(value)=>{
            if a.billing.cheque_action.is_empty()&&!a.billing.refund_mode&&payment_target(a).is_some()&&(!value||a.billing.credit_available>0){
                a.billing.use_credit=value;a.billing.payment_amount.clear();a.billing.payment_reference.clear();invalidate_receipt(a);
            }
        },
        Message::PaymentCreditMax=>{
            if a.billing.use_credit{
                let due=if a.billing.payment_customer.is_some(){
                    a.billing.receipt_choices.iter().filter(|p|a.billing.receipt_selection.contains(&p.invoice)).map(|p|p.due).fold(0i64,i64::saturating_add)
                }else{a.billing.invoices.iter().find(|i|Some(i.id)==a.billing.invoice_id).map_or(0,|i|i.total-i.paid)};
                a.billing.payment_amount=price_input(Some(due.min(a.billing.credit_available)));invalidate_receipt(a);
            }
        },
        Message::PaymentAllowAdvance(value)=>{a.billing.receipt_advance=value&&a.billing.receipt_plan.as_ref().is_some_and(|r|r.advance>0&&matches!(r.target,database::PaymentTarget::Customer(_)));},
        Message::PaymentBack=>invalidate_receipt(a),
        Message::PaymentCancel=>{if receipt_dirty(a){a.billing.receipt_discard=true;}else{clear_receipt(a);load_receipt_choices(a,p);}},
        Message::PaymentKeep=>a.billing.receipt_discard=false,
        Message::PaymentDiscard=>{if a.billing.receipt_discard{clear_receipt(a);load_receipt_choices(a,p);}},
        Message::PaymentFinish=>{if a.billing.receipt_completed.is_some()||a.billing.refund_completed.is_some()||a.billing.cheque_registered.is_some(){clear_receipt(a);a.billing.invoice_id=None;a.billing.payment_customer=None;}},

        Message::PaymentToCustomer=>{
            if let Some(database::PaymentTarget::Invoice(id))=payment_target(a){
                match database::preview_receipt(p,database::PaymentTarget::Invoice(id),1,None){
                    Ok(plan)=>{a.billing.payment_customer=Some(plan.dentist);a.billing.invoice_id=None;invalidate_receipt(a);load_receipt_choices(a,p);},
                    Err(e)=>a.billing.receipt_error=format!("Compte client indisponible : {e}")
                }
            }
        },
        Message::PreviewCustomerPayment=>{
            if a.page!=Page::Payments{return;}
            invalidate_receipt(a);
            let (Some(target),Some(amount))=(payment_target(a),database::parse_price(&a.billing.payment_amount))else{a.billing.receipt_error="Saisissez un montant valide.".into();return;};
            if amount<=0{a.billing.receipt_error="Le montant doit être supérieur à zéro.".into();return;}
            if a.billing.refund_mode{
                let database::PaymentTarget::Customer(dentist)=target else{return;};
                if !a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin){return;}
                if !database::REFUND_METHODS.contains(&a.billing.payment_method.as_str())||a.billing.refund_reason.trim().is_empty(){a.billing.receipt_error="Motif obligatoire.".into();return;}
                if let Err(e)=database::validate_transaction(p,&a.billing.payment_method,&a.billing.payment_reference,&a.billing.transaction,true){a.billing.receipt_error=e;return;}
                match database::preview_refund(p,dentist,amount){Ok(plan)=>a.billing.refund_plan=Some(plan),Err(_)=>a.billing.receipt_error="Montant supérieur à l’avance disponible ou solde modifié.".into()};return;
            }
            let selection=matches!(target,database::PaymentTarget::Customer(_)).then_some(a.billing.receipt_selection.as_slice());
            if a.billing.use_credit{
                match database::preview_advance(p,target,amount,selection){
                    Ok(plan)=>{a.billing.payment_preview=plan.allocation.allocations.clone();a.billing.receipt_plan=Some(plan.allocation.clone());a.billing.credit_plan=Some(plan);},
                    Err(_)=>a.billing.receipt_error="Avance insuffisante, montant supérieur au solde sélectionné ou factures modifiées. Vérifiez le montant et la sélection.".into(),
                }
                return;
            }
            if a.billing.cheque_action=="cleared"{
                let Some(q)=a.billing.cheques.iter().find(|q|Some(q.id)==a.billing.cheque_selected&&q.state=="deposited")else{return;};
                if amount!=q.amount||target!=database::PaymentTarget::Customer(q.dentist){a.billing.receipt_error="Le montant du chèque est fixe.".into();return;}
                match database::preview_receipt(p,target,amount,selection){Ok(plan)=>a.billing.receipt_plan=Some(plan),Err(e)=>a.billing.receipt_error=e.to_string()}return;
            }
            if a.billing.payment_method=="Chèque"{
                let Ok(plan)=database::preview_receipt(p,target,amount,Some(&[])).or_else(|_|database::preview_receipt(p,target,amount,None))else{a.billing.receipt_error="Client indisponible.".into();return;};
                if let Err(e)=database::validate_cheque(p,plan.dentist,&a.billing.payment_reference,&a.billing.cheque_draft,&a.billing.transaction){a.billing.receipt_error=e;return;}
                a.billing.cheque_registration=Some((plan.dentist,amount));return;
            }
            if let Err(e)=database::validate_transaction(p,&a.billing.payment_method,&a.billing.payment_reference,&a.billing.transaction,false){a.billing.receipt_error=e;return;}
            match database::preview_receipt(p,target,amount,selection){
                Ok(plan) if plan.advance>0&&matches!(target,database::PaymentTarget::Invoice(_))=>{a.billing.receipt_error="Montant supérieur au solde. Ouvrez le compte client pour répartir le versement ou conserver une avance.".into();},
                Ok(plan)=>{a.billing.payment_preview=plan.allocations.clone();a.billing.receipt_plan=Some(plan);},
                Err(e)=>a.billing.receipt_error=format!("Répartition impossible. Actualisez les factures : {e}")
            }
        },
        Message::RecordCustomerPayment=>{
            if a.page!=Page::Payments{return;}
            if let Some((dentist,amount))=a.billing.cheque_registration{
                match database::register_cheque(p,dentist,amount,&a.billing.payment_reference,&a.billing.cheque_draft,&a.billing.transaction,&a.account.as_ref().unwrap().username){
                    Ok(id)=>{clear_receipt(a);a.billing.cheque_registered=Some(id);if let Err(e)=refresh(a){a.billing.receipt_error=e.to_string();}},
                    Err(e)=>{invalidate_receipt(a);a.billing.receipt_error=format!("Chèque non enregistré : {e}");}
                }return;
            }
            if a.billing.refund_mode{
                let Some(plan)=a.billing.refund_plan.clone()else{a.billing.receipt_error="Vérifiez le remboursement avant confirmation.".into();return;};
                if !a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin)||payment_target(a)!=Some(database::PaymentTarget::Customer(plan.dentist))||database::parse_price(&a.billing.payment_amount)!=Some(plan.amount){return;}
                match database::record_refund_detailed(p,&plan,&a.billing.payment_method,&a.billing.payment_reference,&a.billing.refund_reason,&a.account.as_ref().unwrap().username,&a.billing.transaction){
                    Ok(id)=>{clear_receipt(a);a.billing.completed_transaction_id=Some(id);a.billing.refund_completed=Some(plan);if let Err(e)=refresh(a){a.billing.receipt_error=format!("Remboursement enregistré, actualisation impossible : {e}");}else{load_receipt_choices(a,p);}},
                    Err(e)=>{invalidate_receipt(a);let _=refresh(a);load_receipt_choices(a,p);a.billing.receipt_error=format!("Aucun remboursement enregistré. Vérifiez le solde : {e}");}
                }return;
            }
            let Some(plan)=a.billing.receipt_plan.clone()else{a.billing.receipt_error="Vérifiez le règlement avant de confirmer.".into();return;};
            if payment_target(a)!=Some(plan.target)||database::parse_price(&a.billing.payment_amount)!=Some(plan.received){invalidate_receipt(a);a.billing.receipt_error="Le versement a changé. Vérifiez à nouveau.".into();return;}
            let selection=matches!(plan.target,database::PaymentTarget::Customer(_)).then_some(a.billing.receipt_selection.as_slice());
            let using_credit=a.billing.use_credit;
            let actor=&a.account.as_ref().unwrap().username;
            let result=if a.billing.cheque_action=="cleared"{
                match a.billing.cheque_selected{Some(id)=>database::clear_cheque_checked(p,id,&plan,&a.billing.receipt_selection,a.billing.receipt_advance,&a.billing.cheque_date,actor).map(Some),None=>Err(rusqlite::Error::InvalidQuery)}
            }else if using_credit{
                match a.billing.credit_plan.as_ref(){Some(credit) if credit.allocation==plan=>database::apply_advance_checked(p,credit,selection,actor).map(|_|None),_=>Err(rusqlite::Error::InvalidQuery)}
            }else{database::record_receipt_detailed(p,&plan,selection,a.billing.receipt_advance,&a.billing.payment_method,&a.billing.payment_reference,actor,&a.billing.transaction).map(Some)};
            match result{
                Ok(id)=>{
                    clear_receipt(a);a.billing.completed_transaction_id=id;
                    a.billing.receipt_completed=Some(plan.clone());a.billing.credit_completed=using_credit;
                    a.billing.receipt_success=if using_credit{format!("Avance affectée : {}.",database::money(plan.received,&a.money_mode))}else{format!("Règlement enregistré : {}. Avance : {}.",database::money(plan.received,&a.money_mode),database::money(plan.advance,&a.money_mode))};
                    if let Err(e)=refresh(a){a.billing.receipt_error=format!("Versement enregistré, actualisation impossible : {e}");}else{load_receipt_choices(a,p);}
                },
                Err(e)=>{
                    let selected=a.billing.receipt_selection.clone();
                    invalidate_receipt(a);
                    let _=refresh(a);load_receipt_choices(a,p);
                    a.billing.receipt_selection.retain(|id|selected.contains(id));
                    a.billing.receipt_error=format!("Aucun versement enregistré. Les soldes ont été actualisés si disponibles. Vérifiez de nouveau la répartition : {e}");
                }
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
        Message::OpenInvoice(id)=>{if a.page==Page::Payments&&(!a.billing.payment_amount.trim().is_empty()||!a.billing.payment_preview.is_empty()||!a.billing.payment_reference.trim().is_empty()){a.billing.receipt_error="Annulez ou confirmez le règlement en cours avant de changer de facture.".into();return;}if !matches!(a.page,Page::Invoices|Page::Payments|Page::Orders)||!a.billing.invoices.iter().any(|i|i.id==id){return;}let follow=a.page==Page::Invoices&&a.documents.pdf.is_some()&&a.billing.invoice_id!=Some(id);a.billing.invoice_selection.clear();a.billing.invoice_discount.clear();a.billing.invoice_order=None;a.billing.invoice_number.clear();a.billing.invoice_id=Some(id);a.billing.payment_customer=None;clear_receipt(a);a.billing.payment_method="Espèces".into();if let Err(e)=refresh(a){a.message=e.to_string();}else if a.page==Page::Payments{load_receipt_choices(a,p);}else if follow{let result=a.path.as_ref().ok_or_else(||"Base indisponible.".to_owned()).and_then(|p|invoice_preview_path(p,id));match result{Ok(path)=>show_pdf(a,path),Err(e)=>{a.documents.pdf=None;a.message=format!("Aperçu impossible : {e}");}}}},
        Message::PaymentDate(s)=>{a.billing.transaction.date=s;invalidate_receipt(a);},
        Message::PaymentEvidenceChoose=>{
            if !a.billing.use_credit{
                if let Some(path)=rfd::FileDialog::new().add_filter("Justificatif",&["pdf","png","jpg","jpeg"]).pick_file(){
                    match database::PaymentEvidence::from_path(&path){Ok(e)=>{a.billing.transaction.evidence=Some(e);invalidate_receipt(a);},Err(e)=>a.billing.receipt_error=e}
                }
            }
        },
        Message::PaymentEvidenceRemove=>{a.billing.transaction.evidence=None;invalidate_receipt(a);},
        Message::PaymentAmount(s)=>{if a.billing.cheque_action!="cleared"{a.billing.payment_amount=s;invalidate_receipt(a);}}, Message::PaymentMethod(s)=>{if a.billing.cheque_action!="cleared"{a.billing.payment_method=s;if a.billing.payment_method=="Chèque"&&a.billing.cheque_draft.institution.is_empty(){a.billing.cheque_draft.institution="Algérie Poste".into();a.billing.cheque_draft.issued_on=database::transaction_today(p).unwrap_or_default();}invalidate_receipt(a);}}, Message::PaymentReference(s)=>{a.billing.payment_reference=s;invalidate_receipt(a);},
        _=>unreachable!("non-billing event routed to billing handler"),
    }
}
