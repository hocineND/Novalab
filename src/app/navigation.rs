//! Workspace transition policy and transient selection cleanup.
use super::App;
use super::prescription::{stash_order_draft,clear_rx};
use super::commercial::clear_tariff;

pub(super) fn can_leave_editor(a:&mut App)->bool{
    if a.case_job.is_some()||a.order_metadata_edit.is_some()||(a.rx_open&&!a.rx_new_order)||a.edit_id.is_some(){
        a.message="Terminez ou annulez la modification en cours avant de changer de dossier.".into();return false;
    }
    true
}
pub(super) fn clear_case_selection(a:&mut App){
    a.case_order=None;a.case_folder=None;a.case_entries.clear();a.case_source.clear();
}
pub(super) fn leave_workspace(a:&mut App){
    stash_order_draft(a);clear_rx(a);a.pdf=None;a.calendar=None;a.record_action=None;
    clear_case_selection(a);a.inspected_order=None;a.inspected_prostheses.clear();
    a.order=None;a.prostheses.clear();a.history_id=None;a.history.clear();a.assignments.clear();
    a.edit_id=None;a.production_editor=0;a.rework_target=None;a.inspection_checks.clear();a.retouch_checks.clear();a.reason.clear();a.edit_batch.clear();a.edit_tech.clear();a.revised_due.clear();
    a.costing_id=None;a.costing=Default::default();a.cost_description.clear();a.cost_minutes.clear();a.cost_amount.clear();
    a.invoice_id=None;a.invoice_order=None;a.invoice_selection.clear();a.invoice_number.clear();a.invoice_discount.clear();a.invoice_tab=0;
    a.payment_customer=None;a.payment_amount.clear();a.payment_preview.clear();a.payment_reference.clear();a.payment_method="Espèces".into();
    clear_tariff(a);a.tariff_history_target=None;a.price_dentist=None;a.price_item=None;a.custom_price.clear();
    a.search.clear();a.client_query.clear();a.catalogue_query.clear();
}

#[cfg(test)]
mod navigation_tests{
    use super::*;
    use crate::app::prescription::restore_order_draft;
    #[test]fn preserves_new_order_and_clears_old_context(){
        let mut a=App::default();a.rx_open=true;a.rx_new_order=true;a.kind="Bridge".into();a.patient_ref="TEST".into();a.rx_personnel_id=Some(2);a.order=Some(10);a.invoice_id=Some(5);
        assert!(can_leave_editor(&mut a));leave_workspace(&mut a);
        assert!(a.saved_order_draft.is_some());assert!(a.order.is_none());assert!(a.invoice_id.is_none());assert!(!a.rx_open);
        restore_order_draft(&mut a);assert_eq!(a.kind,"Bridge");assert_eq!(a.patient_ref,"TEST");assert_eq!(a.rx_personnel_id,Some(2));assert!(a.rx_open);
        a.rx_new_order=false;assert!(!can_leave_editor(&mut a));
    }
}
