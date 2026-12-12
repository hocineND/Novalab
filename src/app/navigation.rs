//! Workspace transition policy and transient selection cleanup.
#[cfg(test)]
use super::{PrescriptionEditor,PrescriptionTask};
use super::App;
use super::prescription::clear_rx;
use super::commercial::clear_tariff;

pub(super) fn can_leave_editor(a:&mut App)->bool{
    if !a.digital_drop.is_empty(){a.message="Terminez ou annulez l’examen des fichiers avant de quitter.".into();return false;}
    if a.expense_edit_id.is_some(){a.message="Enregistrez ou annulez la correction de dépense avant de quitter.".into();return false;}
    if !a.inventory.obligation_reference.is_empty()||!a.inventory.obligation_issued_on.is_empty()||!a.inventory.obligation_due_on.is_empty()||!a.inventory.obligation_total.is_empty()||!a.inventory.obligation_note.is_empty()||a.inventory.supplier_payment_id.is_some()||a.inventory.supplier_void_payment.is_some()||a.inventory.supplier_void_obligation.is_some(){a.message="Enregistrez ou annulez la saisie financière fournisseur avant de quitter.".into();return false;}
    if a.page==super::Page::Payments&&super::commercial::receipt_dirty(a){a.billing.receipt_discard=true;return false;}
    if a.plan_editor.dirty||a.plan_editor.overhead_dirty{a.message="Enregistrez ou annulez les modifications du modèle de production.".into();return false;}
    if a.production.cost_draft_pending(){a.message="Enregistrez ou annulez la saisie de coût avant de quitter.".into();return false;}
    if a.resource_editor.open&&a.resource_editor.dirty{a.message="Enregistrez ou annulez les modifications de la ressource.".into();return false;}
    if a.inventory.recipe.open&&a.inventory.recipe.dirty{a.message="Enregistrez ou annulez le modèle de consommation avant de quitter.".into();return false;}
    if a.documents.case_job.is_some()||a.order_metadata_edit.is_some()||a.rx.editor.is_open()||a.production.editor.is_open()||a.production.consumption.is_some(){
        a.message="Terminez ou annulez la modification en cours avant de changer de dossier.".into();return false;
    }
    true
}
pub(super) fn clear_case_selection(a:&mut App){
    a.documents.case_order=None;a.documents.case_folder=None;a.documents.case_entries.clear();a.documents.case_source.clear();
}
pub(super) fn select_case_order(a:&mut App,order:i64,tab:super::state::CaseTab){
    a.case.order=Some(order);a.case.restoration=None;a.case.tab=tab;
    a.linked_category=None;
    a.case_history_order=None;a.case_history.clear();a.case_history_error.clear();
}
pub(super) fn clear_dossier_selection(a:&mut App){
    a.case=Default::default();
    clear_case_selection(a);
    a.inspected_order=None;a.inspected_prostheses.clear();a.inspected_step=None;a.inspected_history.clear();
    a.case_history_order=None;a.case_history.clear();a.case_history_error.clear();
    a.digital_order=None;a.digital_linked.clear();a.digital_preview=None;a.digital_preview_job=None;
    a.linked_category=None;
    a.revision_source=None;a.revision_comparison=None;a.documents.pdf=None;
}
pub(super) fn leave_workspace(a:&mut App){
    a.case=Default::default();
    a.patients.clear();a.patient_aliases.clear();
    let catalogue_review=a.cad_mapping.review.take();
    a.cad_mapping=Default::default();
    a.cad_mapping.review=catalogue_review;
    a.cad_launch_pending=None;a.cad_configuration=None;a.cad_apps.clear();a.cad_discovery_job=None;a.cad_discovery_done=false;a.cad_discovery_partial=false;a.cad_discovery_unavailable=0;a.cad_discovery_error.clear();
    a.dentaldb_review=None;a.dentaldb_review_job=None;a.dentaldb_review_error.clear();a.dentaldb_source=None;a.dentaldb_cases.clear();a.dentaldb_case=None;a.dentaldb_more=false;
    a.expanded_registry=None;
    a.dossier_dentist=None;a.dossier_patient=None;a.dossier_patient_reference=None;a.dossier_unlinked=false;a.dossier_perspective=Default::default();
    a.digital_preview=None;a.digital_preview_job=None;
    a.digital_drop_inbox=false;
    a.revision_source=None;a.revision_comparison=None;a.digital_order=None;a.digital_linked.clear();
    a.linked_category=None;
    a.digital_selected=None;a.digital_target_query.clear();a.digital_targets.clear();a.digital_target=None;
    a.digital_assets.clear();a.digital_query.clear();a.digital_filter=None;a.digital_offset=0;a.digital_total=0;
    clear_rx(a);a.documents.print_choice=None;a.documents.pdf=None;a.calendar=None;a.record_action=None;
    clear_case_selection(a);a.inspected_order=None;a.inspected_prostheses.clear();a.inspected_step=None;a.inspected_history.clear();a.registry_prostheses.clear();
    a.case_history_order=None;a.case_history.clear();a.case_history_error.clear();
    a.production.detail_id=None;a.production.order=None;a.production.prostheses.clear();a.production.history_id=None;a.production.history_step=None;a.production.history.clear();a.production.assignments.clear();
    a.production.close_editor();a.production.consumption=None;a.production.revised_due.clear();
    a.production.cost_resolution=None;a.production.cost_resolution_amount.clear();a.production.cost_resolution_reason.clear();a.production.cost_history.clear();
    a.production.reset_cost_workspace();
    a.billing.invoice_id=None;a.billing.invoice_order=None;a.billing.invoice_selection.clear();a.billing.invoice_number.clear();a.billing.invoice_discount.clear();a.billing.invoice_tab=0;
    a.billing.payment_customer=None;super::commercial::clear_receipt(a);a.billing.payment_method="Espèces".into();
    clear_tariff(a);a.catalog.tariff_history_target=None;a.catalog.price_dentist=None;a.catalog.price_item=None;a.catalog.custom_price.clear();
    clear_account_draft(a);
    a.identity_name.clear();a.identity_function.clear();a.own_requests.clear();a.pending_requests.clear();a.review_request=None;a.review_note.clear();
    a.profile_saved=None;a.profile_email.clear();a.profile_phone.clear();
    a.old_password.clear();a.change_password.clear();a.change_confirm.clear();
    a.plan_editor=Default::default();a.resource_editor=Default::default();a.resources.clear();a.inventory.recipe=Default::default();super::inventory::clear_scan(a);
    a.inventory.lot_uses.clear();a.inventory.stock_item=None;a.inventory.stock_lot=None;a.inventory.filter=Default::default();a.inventory.create_item_open=false;a.inventory.product=Default::default();
    a.inventory.stock_name.clear();a.inventory.stock_unit.clear();a.inventory.stock_threshold.clear();a.inventory.lot_batch.clear();a.inventory.lot_expiry.clear();a.inventory.lot_cost.clear();a.inventory.stock_quantity.clear();a.inventory.stock_reason.clear();a.inventory.stock_prosthesis.clear();
    a.scan_open=false;a.barcode_input.clear();
    a.search.clear();a.list_extra=0;a.client_query.clear();a.catalog.catalogue_query.clear();
}

pub(super) fn clear_account_draft(a:&mut App){
    a.new_first.clear();a.new_last.clear();a.new_function.clear();a.new_function_custom=false;a.new_personnel=None;
    a.new_name.clear();a.new_password.clear();a.new_password_confirm.clear();a.new_role=None;
}

#[cfg(test)]
mod navigation_tests{
    use super::*;
    #[test]fn preserves_new_order_and_clears_old_context(){
        let mut a=App::default();a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::NewOrder);a.rx.kind="Bridge".into();a.rx.patient_ref="TEST".into();a.rx.rx_personnel_id=Some(2);a.production.order=Some(10);a.billing.invoice_id=Some(5);
        assert!(!can_leave_editor(&mut a));assert_eq!(a.rx.kind,"Bridge");assert_eq!(a.rx.patient_ref,"TEST");
        clear_rx(&mut a);a.cad_mapping.review=Some(crate::integrations::catalogue::inventory_mapping::CatalogueReview{bytes:std::sync::Arc::new(vec![1]),name:"Reviewed fixture".into(),digest:"0123456789abcdef".repeat(4),works:vec![],materials:vec![]});
        assert!(can_leave_editor(&mut a));leave_workspace(&mut a);
        assert!(a.production.order.is_none());assert!(a.billing.invoice_id.is_none());
        assert_eq!(a.cad_mapping.review.as_ref().map(|r|r.name.as_str()),Some("Reviewed fixture"));
        a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::AddProsthesis);assert!(!can_leave_editor(&mut a));
    }
}
