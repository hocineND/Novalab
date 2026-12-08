//! Workspace transition policy and transient selection cleanup.
use super::App;
use super::prescription::{stash_order_draft,clear_rx};
use super::commercial::clear_tariff;

pub(super) fn can_leave_editor(a:&mut App)->bool{
    if a.documents.case_job.is_some()||a.order_metadata_edit.is_some()||(a.rx.rx_open&&!a.rx.rx_new_order)||a.production.edit_id.is_some(){
        a.message="Terminez ou annulez la modification en cours avant de changer de dossier.".into();return false;
    }
    true
}
pub(super) fn clear_case_selection(a:&mut App){
    a.documents.case_order=None;a.documents.case_folder=None;a.documents.case_entries.clear();a.documents.case_source.clear();
}
pub(super) fn leave_workspace(a:&mut App){
    stash_order_draft(a);clear_rx(a);a.documents.pdf=None;a.calendar=None;a.record_action=None;
    clear_case_selection(a);a.inspected_order=None;a.inspected_prostheses.clear();
    a.production.order=None;a.production.prostheses.clear();a.production.history_id=None;a.production.history.clear();a.production.assignments.clear();
    a.production.edit_id=None;a.production.production_editor=0;a.production.rework_target=None;a.production.inspection_checks.clear();a.production.retouch_checks.clear();a.production.reason.clear();a.production.edit_batch.clear();a.production.edit_tech.clear();a.production.revised_due.clear();
    a.production.costing_id=None;a.production.costing=Default::default();a.production.cost_description.clear();a.production.cost_minutes.clear();a.production.cost_amount.clear();
    a.billing.invoice_id=None;a.billing.invoice_order=None;a.billing.invoice_selection.clear();a.billing.invoice_number.clear();a.billing.invoice_discount.clear();a.billing.invoice_tab=0;
    a.billing.payment_customer=None;a.billing.payment_amount.clear();a.billing.payment_preview.clear();a.billing.payment_reference.clear();a.billing.payment_method="Espèces".into();
    clear_tariff(a);a.catalog.tariff_history_target=None;a.catalog.price_dentist=None;a.catalog.price_item=None;a.catalog.custom_price.clear();
    a.search.clear();a.client_query.clear();a.catalog.catalogue_query.clear();
}

#[cfg(test)]
mod navigation_tests{
    use super::*;
    use crate::app::prescription::restore_order_draft;
    #[test]fn preserves_new_order_and_clears_old_context(){
        let mut a=App::default();a.rx.rx_open=true;a.rx.rx_new_order=true;a.rx.kind="Bridge".into();a.rx.patient_ref="TEST".into();a.rx.rx_personnel_id=Some(2);a.production.order=Some(10);a.billing.invoice_id=Some(5);
        assert!(can_leave_editor(&mut a));leave_workspace(&mut a);
        assert!(a.rx.saved_order_draft.is_some());assert!(a.production.order.is_none());assert!(a.billing.invoice_id.is_none());assert!(!a.rx.rx_open);
        restore_order_draft(&mut a);assert_eq!(a.rx.kind,"Bridge");assert_eq!(a.rx.patient_ref,"TEST");assert_eq!(a.rx.rx_personnel_id,Some(2));assert!(a.rx.rx_open);
        a.rx.rx_new_order=false;assert!(!can_leave_editor(&mut a));
    }
}
