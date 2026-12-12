use crate::{auth, database};
use crate::auth::Role;
use crate::database::{Dentist,Order,Prosthesis,CatalogueItem};
use super::messages::{Page,OrderFilter};
use std::path::PathBuf;

#[derive(Default)]
pub(crate) struct App {
    pub(crate) preparation:database::PreparationForm,
    pub(crate) window_width:f32,
    pub(crate) case:CaseState,
    pub(crate) dossier_dentist:Option<i64>,pub(crate) dossier_patient:Option<i64>,pub(crate) dossier_patient_reference:Option<String>,pub(crate) dossier_unlinked:bool,
    pub(crate) dossier_perspective:DossierPerspective,
    pub(crate) patients:Vec<database::Patient>,pub(crate) patient_aliases:Vec<database::PatientAlias>,
    pub(crate) dossier_resume:Option<DossierResume>,
    pub(crate) cad_mapping:CadMappingEditor,
    pub(crate) cad_configuration:Option<crate::integrations::configuration_report::Report>,
    pub(crate) cad_launch_pending:Option<crate::integrations::DetectedApplication>,
    pub(crate) cad_apps:Vec<crate::integrations::DetectedApplication>,
    pub(crate) cad_discovery_job:Option<u64>,
    pub(crate) cad_discovery_done:bool,
    pub(crate) cad_discovery_partial:bool,
    pub(crate) cad_discovery_unavailable:usize,
    pub(crate) cad_discovery_error:String,
    pub(crate) dentaldb_review:Option<crate::integrations::dentaldb::Summary>,
    pub(crate) dentaldb_source:Option<PathBuf>,
    pub(crate) dentaldb_cases:Vec<i64>,
    pub(crate) dentaldb_more:bool,
    pub(crate) dentaldb_case:Option<crate::integrations::dentaldb::TechnicalReview>,
    pub(crate) dentaldb_review_job:Option<u64>,
    pub(crate) dentaldb_review_error:String,
    pub(crate) plan_editor:ProductionPlanEditor,
    pub(crate) resource_editor:ResourceEditor,pub(crate) resources:Vec<database::CostResource>,
    pub(crate) inventory:InventoryState,
    pub(crate) expanded_registry:Option<i64>,
    pub(crate) home_date:String,
    pub(crate) catalog:CatalogueState,
    pub(crate) production:ProductionState,
    pub(crate) rx:ReceptionState,
    pub(crate) documents:DocumentState,
    pub(crate) billing:BillingState,
    pub(crate) registry_prostheses:std::collections::BTreeMap<i64,Vec<database::RegistryProsthesis>>,pub(crate) inspected_step:Option<(i64,String)>,pub(crate) inspected_history:Vec<database::HistoryEntry>,pub(crate) case_history_order:Option<i64>,pub(crate) case_history:Vec<CaseHistoryRecord>,pub(crate) case_history_error:String,pub(crate) inspected_order:Option<i64>,pub(crate) inspected_prostheses:Vec<database::Prosthesis>,
    pub(crate) order_metadata_edit:Option<i64>,
    
    
    
    
    pub(crate) show_cancelled_orders:bool,
    pub(crate) record_action:Option<database::RecordAction>,pub(crate) show_archived_dentists:bool,
    
    
    
    pub(crate) barcode_input:String,pub(crate) scan_open:bool,
    pub(crate) calendar:Option<crate::calendar::Calendar>,
    pub(crate) dentist_title:Option<String>,pub(crate) first_name:String,pub(crate) practice:String,pub(crate) email:String,pub(crate) phone:String,pub(crate) edit_dentist:Option<i64>,
    pub(crate) appearance_mode:String,pub(crate) accent:String,
    pub(crate) thermal:crate::thermal::Settings,
    pub(crate) thermal_saved:crate::thermal::Settings,

    pub(crate) compact_nav:bool, pub(crate) nav_expanded:u8, pub(crate) stock_tab:super::StockTab, pub(crate) cheques_only:bool, pub(crate) shelf_pending:usize, pub(crate) settings_tab:super::SettingsTab, pub(crate) client_query:String, 
    pub(crate) update_advanced:bool,
    pub(crate) update_token:String,pub(crate) update_dev:bool,pub(crate) update_busy:bool,pub(crate) update_available:Option<crate::updates::Available>,pub(crate) update_downloaded:Option<crate::updates::Downloaded>,pub(crate) update_status:String,
    pub(crate) update_file:String, pub(crate) update_hash:String,
    pub(crate) agenda:Vec<database::AgendaEntry>, pub(crate) agenda_title:String, pub(crate) agenda_date:String, pub(crate) agenda_time:String,
    pub(crate) audit_entries:Vec<String>, pub(crate) daily_backup:bool, pub(crate) old_password:String, pub(crate) change_password:String, pub(crate) change_confirm:String,
    pub(crate) backup_job:Option<u64>,
    pub(crate) blender_returns:Vec<crate::integrations::blender::ReturnSession>,
    pub(crate) revision_source:Option<(i64,i64,PathBuf,crate::digital_storage::RevisionFingerprint,Vec<i64>)>,
    pub(crate) revision_comparison:Option<(i64,i64,crate::digital_storage::RevisionComparison)>,
    pub(crate) digital_order:Option<i64>,
    pub(crate) digital_linked:Vec<database::LinkedAsset>,
    pub(crate) linked_category:Option<database::AssetCategory>,
    pub(crate) digital_selected:Option<i64>,
    pub(crate) digital_preview:Option<(Option<i64>,i64,crate::digital_storage::AssetPreview)>,
    pub(crate) mesh_expanded:bool,
    pub(crate) mesh_mode:crate::mesh_viewer::gpu::DisplayMode,
    pub(crate) mesh_projection:crate::mesh_viewer::gpu::Projection,
    pub(crate) mesh_section:crate::mesh_viewer::section::Section,
    pub(crate) mesh_measurement:crate::mesh_viewer::measurement::Measurement,
    pub(crate) mesh_inspection:crate::mesh_viewer::inspection::Options,
    pub(crate) mesh_integrity:crate::mesh_viewer::integrity::State,
    pub(crate) mesh_scene_selection:Vec<i64>,
    pub(crate) mesh_scene_ids:Vec<i64>,
    pub(crate) mesh_scene_styles:Vec<crate::mesh_viewer::scene::ModelStyle>,
    pub(crate) digital_preview_job:Option<(u64,Option<i64>,i64)>,
    pub(crate) digital_target_query:String,
    pub(crate) digital_target_job:Option<u64>,
    pub(crate) digital_target_page:usize,pub(crate) digital_target_more:bool,
    pub(crate) digital_targets:Vec<database::AssetTarget>,
    pub(crate) digital_target:Option<database::AssetTarget>,
    pub(crate) digital_pdf_owner:Option<(Option<i64>,i64)>,
    pub(crate) digital_assets:Vec<database::DigitalAsset>,
    pub(crate) digital_discard:Option<i64>,
    pub(crate) digital_query:String,
    pub(crate) digital_filter:Option<database::AssetCategory>,
    pub(crate) digital_offset:usize,
    pub(crate) digital_list_scroll:f32,
    pub(crate) digital_total:usize,
    pub(crate) digital_drop:Vec<crate::digital_storage::ImportEntry>,
    pub(crate) digital_drop_order:Option<(i64,String)>,
    pub(crate) digital_drop_inbox:bool,
    pub(crate) digital_job:Option<u64>,
    pub(crate) digital_error:String,
    pub(crate) profile_photo_job:Option<u64>,
    pub(crate) backup_source:String, pub(crate) backup_confirmation:String, pub(crate) backup_password:String,
    pub(crate) profile_photo:Option<iced::widget::image::Handle>,pub(crate) identity_name:String,pub(crate) identity_function:String,pub(crate) own_requests:Vec<crate::profiles::Request>,pub(crate) pending_requests:Vec<crate::profiles::Request>,pub(crate) review_request:Option<i64>,pub(crate) review_note:String,pub(crate) notices:Vec<crate::profiles::Notice>,pub(crate) unread_notices:i64,
    pub(crate) profile_saved:Option<auth::ContactDetails>, pub(crate) profile_email:String,pub(crate) profile_phone:String,
    pub(crate) remembered_accounts:Vec<crate::login_memory::Identity>, pub(crate) selected_login:Option<i64>, pub(crate) remember_login:bool,
    pub(crate) account:Option<auth::Account>, pub(crate) setup:bool, pub(crate) login_name:String, pub(crate) password:String, pub(crate) confirm:String, pub(crate) new_first:String,pub(crate) new_last:String,pub(crate) new_function:String,pub(crate) new_function_custom:bool,pub(crate) new_personnel:Option<i64>,pub(crate) new_password_confirm:String,pub(crate) new_name:String, pub(crate) new_password:String, pub(crate) new_role:Option<Role>, pub(crate) accounts:Vec<auth::Account>, pub(crate) failed_until:Option<std::time::Instant>,
    pub(crate) path: Option<PathBuf>, pub(crate) dentists: Vec<Dentist>, pub(crate) orders: Vec<Order>,
     pub(crate) page: Page, pub(crate) dark: bool, pub(crate) message: String,pub(crate) feedback_token:u64,
    pub(crate) name: String,   
     
    
        
           
       pub(crate) filter: OrderFilter,

    pub(crate) issuer:database::InvoiceIdentity,pub(crate) organization:database::LabOrganization,
    pub(crate) finance_tab:u8,pub(crate) profit_dentist:Option<i64>,pub(crate) profit_order:Option<i64>,

       pub(crate) money_mode:String,
       
    pub(crate) expenses:Vec<database::Expense>, pub(crate) expense_edit_id:Option<i64>,pub(crate) expense_category:String, pub(crate) expense_description:String, pub(crate) expense_amount:String, pub(crate) expense_date:String,
    pub(crate) finance:database::Finance, pub(crate) finance_month:String,
      
        
        
    pub(crate) personnel:Vec<database::Personnel>, pub(crate) staff_name:String, pub(crate) staff_account:Option<i64>, pub(crate) staff_specialty:String, pub(crate) staff_custom_function:bool, 
    
    pub(crate) staff_workload:Vec<database::StaffWorkload>,
    
    
    pub(crate) search: String,
    pub(crate) list_extra:usize,
}

#[derive(Debug,Default,Clone,Copy,PartialEq,Eq)]
pub(crate) struct CaseState { pub(crate) order:Option<i64>, pub(crate) restoration:Option<i64>, pub(crate) tab:CaseTab }
#[derive(Debug)]
pub(crate) struct CaseHistoryRecord{pub(crate) label:String,pub(crate) entries:Vec<database::HistoryEntry>,pub(crate) assignments:Vec<database::Assignment>,pub(crate) consumption:Vec<database::ConsumptionEntry>}
#[derive(Debug,Default,Clone,Copy,PartialEq,Eq)]
pub(crate) enum CaseTab { #[default] Summary, Prescription, Files, Production, Traceability, History }
#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
pub(crate) enum DossierPerspective { #[default] ByDentist, ByPatient }

#[derive(Default)]
pub(crate) struct BillingState {
    pub(crate) invoices:Vec<database::Invoice>,
    pub(crate) invoice_id:Option<i64>,
    pub(crate) invoice_order:Option<i64>,
    pub(crate) invoice_selection:Vec<i64>,
    pub(crate) invoice_discount:String,
    pub(crate) issued_discount:i64,
    pub(crate) payment_preview:Vec<database::PaymentAllocation>,
    pub(crate) receipt_plan:Option<database::ReceiptPlan>,
    pub(crate) receipt_choices:Vec<database::PaymentAllocation>,
    pub(crate) receipt_selection:Vec<i64>,
    pub(crate) receipt_advance:bool,
    pub(crate) receipt_error:String,
    pub(crate) receipt_success:String,
    pub(crate) receipt_completed:Option<database::ReceiptPlan>,
    pub(crate) receipt_discard:bool,
    pub(crate) use_credit:bool,
    pub(crate) credit_available:i64,
    pub(crate) credit_plan:Option<database::AdvancePlan>,
    pub(crate) credit_completed:bool,
    pub(crate) refund_mode:bool,
    pub(crate) refund_reason:String,
    pub(crate) transaction:database::TransactionDetails,
    pub(crate) completed_transaction_id:Option<i64>,
    pub(crate) cheques:Vec<database::Cheque>,
    pub(crate) cheque_draft:database::ChequeDraft,
    pub(crate) cheque_registration:Option<(i64,i64)>,
    pub(crate) cheque_registered:Option<i64>,
    pub(crate) cheque_selected:Option<i64>,
    pub(crate) cheque_action:String,
    pub(crate) cheque_reason:String,
    pub(crate) cheque_date:String,
    pub(crate) refund_plan:Option<database::RefundPlan>,
    pub(crate) refund_completed:Option<database::RefundPlan>,
    pub(crate) refunds:Vec<database::AdvanceRefund>,
    pub(crate) invoice_tab:u8,
    pub(crate) customer_balances:Vec<database::CustomerBalance>,
    pub(crate) payment_customer:Option<i64>,
    pub(crate) invoiced_order_ids:Vec<i64>,
    pub(crate) invoice_candidates:Vec<database::InvoiceCandidate>,
    pub(crate) invoice_number:String,
    pub(crate) suggested_invoice_number:String,
    pub(crate) invoice_lines:Vec<database::InvoiceDetail>,
    pub(crate) payments:Vec<database::Payment>,
    pub(crate) payment_amount:String,
    pub(crate) payment_method:String,
    pub(crate) payment_reference:String,
}

/// Session-local identifiers only; never retain an arbitrary path or cached clinical bytes.
#[derive(Debug,Clone)]
pub(crate) struct DossierResume {
    pub(crate) perspective:DossierPerspective,pub(crate) patient:Option<i64>,pub(crate) reference:Option<String>,pub(crate) unlinked:bool,
    pub(crate) dentist:Option<i64>,pub(crate) order:Option<i64>,pub(crate) search:String,
    pub(crate) linked_open:bool,pub(crate) asset:Option<i64>,
    pub(crate) legacy_pdf:Option<(crate::case_files::Folder,String)>,
}
#[derive(Default)]
pub(crate) struct DocumentState {
    pub(crate) pdf:Option<crate::pdf_viewer::Viewer>,
    pub(crate) print_choice:Option<(i64,Option<i64>,crate::pdf_viewer::PrintFormat)>,
    pub(crate) pdf_render_job:Option<u64>,
    pub(crate) pdf_io_job:Option<u64>,
    pub(crate) case_job:Option<u64>,
    pub(crate) case_order:Option<i64>,
    pub(crate) case_folder:Option<crate::case_files::Folder>,
    pub(crate) case_entries:Vec<crate::case_files::CaseEntry>,
    pub(crate) case_source:String,
}

#[derive(Default)]
pub(crate) struct ReceptionState {
    pub(crate) external_reference:Option<crate::integrations::dentaldb::TechnicalReview>,
    pub(crate) received:String,
    pub(crate) patient_ref:String,
    pub(crate) patient_id:Option<i64>,pub(crate) patient_search:String,pub(crate) new_patient_name:String,
    pub(crate) agreed_price:String,
    pub(crate) cancel_confirm:bool,
    pub(crate) tooth_drag:Option<(u8,bool)>,
    pub(crate) rx_units_open:bool,
    pub(crate) editor:PrescriptionEditor,
    pub(crate) rx_advanced:bool,
    pub(crate) rx_custom_kind:bool,
    pub(crate) rx_custom_material:bool,
    pub(crate) staged_files:Vec<crate::digital_storage::ImportEntry>,
    pub(crate) file_picker:Option<u64>,
    pub(crate) custom_commercial:std::collections::BTreeSet<&'static str>,
    pub(crate) reference:String,
    pub(crate) due:String,
    pub(crate) notes:String,
    pub(crate) dentist:Option<i64>,
    pub(crate) prescription:crate::dental_catalogue::Details,
    pub(crate) rx_personnel_id:Option<i64>,
    pub(crate) kind:String,
    pub(crate) material:String,
    pub(crate) teeth:String,
    pub(crate) shade:String,
    pub(crate) technician:String,
}

#[derive(Default)]
pub(crate) struct ProductionState {
    pub(crate) consumption:Option<ConsumptionDraft>,
    pub(crate) detail_id:Option<i64>,
    pub(crate) prostheses:Vec<Prosthesis>,
    pub(crate) order:Option<i64>,
    pub(crate) editor:ProductionEditor,
    pub(crate) inspection_checks:std::collections::BTreeMap<i64,bool>,
    pub(crate) retouch_checks:std::collections::BTreeSet<i64>,
    pub(crate) rework_target:Option<String>,
    pub(crate) edit_batch:String,
    pub(crate) edit_tech:String,
    pub(crate) reason:String,
    pub(crate) history_id:Option<i64>,pub(crate) history_step:Option<String>,
    pub(crate) history:Vec<database::HistoryEntry>,
    pub(crate) revised_due:String,
    pub(crate) assignments:Vec<database::Assignment>,
    pub(crate) costing_id:Option<i64>,
    pub(crate) usage:ResourceUsageDraft,
    pub(crate) pricing_open:bool,pub(crate) pricing_margin:String,pub(crate) pricing_increment:String,pub(crate) pricing_actual:bool,
    pub(crate) overhead_edit:bool,pub(crate) overhead_minutes:String,pub(crate) overhead_reason:String,pub(crate) overhead_rate:Option<database::OverheadRate>,
    pub(crate) costing:database::RecordedCost,
    pub(crate) cost_history:Vec<database::HistoricalCost>,
    pub(crate) cost_resolution:Option<i64>,pub(crate) cost_resolution_amount:String,pub(crate) cost_resolution_reason:String,
    pub(crate) cost_description:String,
    pub(crate) cost_minutes:String,
    pub(crate) cost_amount:String,
}

#[derive(Debug,Clone)]
pub(crate) struct ConsumptionDraft{
    pub(crate) prosthesis:i64,pub(crate) order:i64,pub(crate) stage:String,
    pub(crate) code:String,pub(crate) resolved_code:String,pub(crate) choices:Vec<database::ConsumptionChoice>,
    pub(crate) lot:Option<i64>,pub(crate) quantity:String,pub(crate) history:Vec<database::ConsumptionEntry>,
}
#[derive(Default)]
pub(crate) struct CatalogueState {
    pub(crate) workflows:Vec<database::Workflow>,
    pub(crate) workflow_kind:String,
    pub(crate) workflow_steps:Vec<String>,
    pub(crate) dental_references:Vec<database::ReferenceEntry>,
    pub(crate) ref_category:String,
    pub(crate) ref_label:String,
    pub(crate) ref_edit:Option<i64>,
    pub(crate) catalogue_query:String,
    pub(crate) prices:Vec<database::ClientPrice>,
    pub(crate) price_dentist:Option<i64>,
    pub(crate) price_item:Option<i64>,
    pub(crate) custom_price:String,
    pub(crate) catalogue_tab:u8,
    pub(crate) tariff_form:bool,
    pub(crate) tariff_reason:String,
    pub(crate) tariff_history:Vec<database::TariffHistory>,
    pub(crate) tariff_history_target:Option<(i64,Option<i64>)>,
    pub(crate) tariff_edit:Option<i64>,
    pub(crate) tariff_per_element:bool,
    pub(crate) rule_target:Option<i64>,pub(crate) rule_draft:Vec<database::TariffRule>,pub(crate) rule_min:String,pub(crate) rule_max:String,pub(crate) rule_sides:String,pub(crate) rule_groups:String,pub(crate) rule_price:String,pub(crate) rule_reason:String,
    pub(crate) tariff_material_cost:String,
    pub(crate) tariff_labour_cost:String,
    pub(crate) tariff_fixed_cost:String,
    pub(crate) catalogue:Vec<CatalogueItem>,
    pub(crate) cat_kind:String,
    pub(crate) cat_material:String,
    pub(crate) cat_price:String,
}

#[derive(Default)]
pub(crate) struct InventoryState {
    pub(crate) recipe:RecipeEditor,
    pub(crate) online_job:Option<u64>,pub(crate) online_result:Option<Result<crate::product_lookup::Lookup,String>>,pub(crate) online_source:Option<crate::product_lookup::Candidate>,
    pub(crate) product:ProductEditor,
    pub(crate) lot_uses:Vec<database::LotUse>,
    pub(crate) filter:crate::app::messages::StockFilter,pub(crate) create_item_open:bool,
    pub(crate) scan_open:bool,pub(crate) scan_code:String,pub(crate) scan_match:Option<database::BarcodeMatch>,pub(crate) receipt_item:Option<i64>,pub(crate) receipt_new:bool,
    pub(crate) receipt_supplier:String,pub(crate) receipt_manufacturer:String,pub(crate) receipt_pack_size:String,pub(crate) receipt_pack_count:String,pub(crate) receipt_purchase_total:String,pub(crate) receipt_delivery_reference:String,pub(crate) receipt_supplier_invoice_reference:String,pub(crate) receipt_received_on:String,pub(crate) receipt_packages:bool,
    pub(crate) suppliers:Vec<String>,pub(crate) supplier_records:Vec<database::StockSupplier>,pub(crate) suppliers_open:bool,pub(crate) supplier_id:Option<i64>,pub(crate) supplier_name:String,pub(crate) supplier_contact:String,pub(crate) supplier_phone:String,pub(crate) supplier_email:String,pub(crate) supplier_address:String,pub(crate) supplier_registration:String,pub(crate) supplier_notes:String,pub(crate) purchases:Vec<database::PurchaseRecord>,
    pub(crate) supplier_obligations_open:bool,pub(crate) supplier_obligations:Vec<database::SupplierObligation>,pub(crate) supplier_obligation_filter:Option<i64>,pub(crate) obligation_supplier:Option<i64>,pub(crate) obligation_reference:String,pub(crate) obligation_issued_on:String,pub(crate) obligation_due_on:String,pub(crate) obligation_total:String,pub(crate) obligation_note:String,
    pub(crate) supplier_payment_id:Option<i64>,pub(crate) supplier_payment_amount:String,pub(crate) supplier_payment_date:String,pub(crate) supplier_payment_method:String,pub(crate) supplier_payment_reference:String,pub(crate) supplier_void_payment:Option<i64>,pub(crate) supplier_void_obligation:Option<i64>,pub(crate) supplier_void_reason:String,
    pub(crate) count_session:Option<database::InventoryCountDraft>,pub(crate) count_lines:Vec<database::InventoryCountLine>,pub(crate) count_values:std::collections::BTreeMap<i64,String>,pub(crate) count_reason:String,pub(crate) count_cancel_confirm:bool,
    pub(crate) receipt_name:String,pub(crate) receipt_unit:String,pub(crate) receipt_threshold:String,pub(crate) receipt_batch:String,pub(crate) receipt_expiry:String,pub(crate) receipt_quantity:String,
    pub(crate) stock:Vec<database::StockItem>,
    pub(crate) lots:Vec<database::StockLot>,
    pub(crate) movements:Vec<database::StockMovement>,
    pub(crate) stock_item:Option<i64>,
    pub(crate) stock_lot:Option<i64>,
    pub(crate) stock_name:String,
    pub(crate) stock_unit:String,
    pub(crate) stock_threshold:String,
    pub(crate) initial_quantity:String,
    pub(crate) initial_batch:String,
    pub(crate) initial_expiry:String,
    pub(crate) lot_batch:String,
    pub(crate) lot_expiry:String,
    pub(crate) stock_quantity:String,
    pub(crate) stock_reason:String,
    pub(crate) stock_prosthesis:String,
    pub(crate) lot_cost:String,
}

/// The editor and its selected record form a single state.
#[derive(Debug,Default,Clone,Copy,PartialEq,Eq)]
pub(crate) enum ProductionEditor {
    #[default]
    Closed,
    Trace(i64),
    Quality(i64),
    Rework(i64),
}
impl ProductionEditor {
    pub(crate) fn target(self)->Option<i64>{
        match self{Self::Closed=>None,Self::Trace(id)|Self::Quality(id)|Self::Rework(id)=>Some(id)}
    }
    pub(crate) fn is_open(self)->bool{self.target().is_some()}
}
impl ProductionState {
    pub(crate) fn close_editor(&mut self){
        self.editor=ProductionEditor::Closed;
        self.inspection_checks.clear();self.retouch_checks.clear();self.rework_target=None;
        self.edit_batch.clear();self.edit_tech.clear();self.reason.clear();
    }
    pub(crate) fn open_editor(&mut self,editor:ProductionEditor){self.close_editor();self.editor=editor;}
}
#[cfg(test)]
mod production_editor_tests{
    use super::*;
    #[test]fn editor_switch_discards_previous_form(){
        let mut state=ProductionState::default();
        assert!(!state.editor.is_open());
        state.open_editor(ProductionEditor::Quality(7));state.inspection_checks.insert(1,true);state.reason="note".into();
        state.open_editor(ProductionEditor::Rework(9));
        assert_eq!(state.editor.target(),Some(9));assert!(state.inspection_checks.is_empty());assert!(state.reason.is_empty());
        state.close_editor();assert_eq!(state.editor,ProductionEditor::Closed);
    }
}

/// A prescription editor is either closed or editing exactly one task.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(crate) enum PrescriptionTask { NewOrder, AddProsthesis, EditProsthesis(i64) }
#[derive(Debug,Default,Clone,Copy,PartialEq,Eq)]
pub(crate) enum PrescriptionEditor {
    #[default]
    Closed,
    Editing(PrescriptionTask),
}
impl PrescriptionEditor {
    pub(crate) fn task(self)->Option<PrescriptionTask>{
        match self{Self::Closed=>None,Self::Editing(task)=>Some(task)}
    }
    pub(crate) fn is_open(self)->bool{self.task().is_some()}
    pub(crate) fn is_new_order(self)->bool{self.task()==Some(PrescriptionTask::NewOrder)}
    pub(crate) fn edit_id(self)->Option<i64>{
        match self.task(){Some(PrescriptionTask::EditProsthesis(id))=>Some(id),_=>None}
    }
}

#[derive(Default)]
pub(crate) struct ProductEditor {
    pub(crate) template_query:String,pub(crate) template_key:Option<String>,
    pub(crate) family:String,pub(crate) brand:String,pub(crate) line:String,pub(crate) reference:String,pub(crate) manufacturer:String,
    pub(crate) attributes:std::collections::BTreeMap<String,String>,
}
impl ProductEditor {
    pub(crate) fn values(&self)->Result<Vec<(&str,database::AttributeValue)>,String>{
        let f=database::family(&self.family).ok_or("Choisissez une famille.")?;
        let mut values=Vec::new();
        for spec in f.attributes{
            let Some(raw)=self.attributes.get(spec.key).map(|s|s.trim()).filter(|s|!s.is_empty()) else{continue;};
            let value=match spec.kind{
                database::ValueKind::Text=>database::AttributeValue::Text(raw.to_owned()),
                database::ValueKind::PositiveMicrometres=>database::AttributeValue::Number(crate::quantity(raw).filter(|n|*n>0).ok_or_else(||format!("{} : dimension positive en mm.",spec.label))?),
                database::ValueKind::PositiveInteger=>database::AttributeValue::Number(raw.parse::<i64>().ok().filter(|n|*n>0).ok_or_else(||format!("{} : entier positif.",spec.label))?),
            };
            values.push((spec.key,value));
        }
        Ok(values)
    }
}

#[derive(Default)]
pub(crate) struct RecipeEditor{
    pub(crate) open:bool,pub(crate) loaded:bool,pub(crate) dirty:bool,
    pub(crate) kind:String,pub(crate) material:String,pub(crate) method:String,
    pub(crate) revision:Option<i64>,pub(crate) rows:Vec<RecipeRow>,
    pub(crate) query:String,pub(crate) elements:String,
    pub(crate) cad_query:String,pub(crate) cad_candidates:Vec<database::CadRecipeCandidate>,
    pub(crate) price_margin:String,pub(crate) price_increment:String,
    pub(crate) preview:Option<Result<(database::MaterialEstimate,database::ProductionEstimate),String>>,
}
#[derive(Debug,Clone)]
pub(crate) struct RecipeRow{pub(crate) item:i64,pub(crate) quantity:String,pub(crate) waste:String,pub(crate) per_element:bool,pub(crate) cad_mapping:Option<i64>}
impl RecipeEditor{
    pub(crate) fn cad_sources(&self)->Vec<(i64,bool,i64)>{self.rows.iter().filter_map(|r|r.cad_mapping.map(|m|(r.item,r.per_element,m))).collect()}
    pub(crate) fn lines(&self)->Result<Vec<database::RecipeLine>,String>{
        self.rows.iter().map(|r|{
            let quantity=crate::quantity(&r.quantity).filter(|n|*n>0).ok_or("Quantité positive obligatoire.")?;
            let waste_bps=database::parse_price(&r.waste).filter(|n|*n<=10000).ok_or("Pertes : 0 à 100 %, deux décimales maximum.")?;
            Ok(database::RecipeLine{item:r.item,quantity,per_element:r.per_element,waste_bps})
        }).collect()
    }
    pub(crate) fn invalidate(&mut self){self.dirty=true;self.preview=None;}
}

#[derive(Default)]
pub(crate) struct ResourceEditor{
    pub(crate) open:bool,pub(crate) dirty:bool,pub(crate) selected:Option<i64>,
    pub(crate) kind:String,pub(crate) name:String,pub(crate) person:Option<i64>,pub(crate) mode:String,
    pub(crate) fields:std::collections::BTreeMap<String,String>,
}
impl ResourceEditor{
    pub(crate) fn field(&self,key:&str)->&str{self.fields.get(key).map(String::as_str).unwrap_or("")}
    pub(crate) fn basis(&self)->Option<database::RateBasis>{
        let money=|k|database::parse_price(self.field(k));
        let integer=|k|self.field(k).trim().parse::<i64>().ok();
        let minutes=||crate::quantity(self.field("hours")).and_then(|v|database::proportional_cost(v,60,1000)).filter(|n|*n>0);
        match self.mode.as_str(){
            "manual"=>Some(database::RateBasis::Manual{hourly:money("hourly")?}),
            "labour_budget"=>Some(database::RateBasis::LabourBudget{annual_budget:money("budget")?,productive_minutes:minutes()?}),
            "machine_budget"=>Some(database::RateBasis::MachineBudget{acquisition:money("acquisition")?,residual:money("residual")?,life_months:integer("life")?,annual_maintenance:money("maintenance")?,productive_minutes:minutes()?,power_watts:integer("power")?,energy_kwh:money("energy")?}),
            _=>None,
        }
    }
}

#[derive(Default)]
pub(crate) struct ResourceUsageDraft{
    pub(crate) selection:Option<(i64,i64)>,pub(crate) minutes:String,pub(crate) description:String,
    pub(crate) void_pending:Option<i64>,pub(crate) manual_open:bool,
}
impl ResourceUsageDraft{
    pub(crate) fn dirty(&self)->bool{self.selection.is_some()||!self.minutes.trim().is_empty()||!self.description.trim().is_empty()}
}

#[derive(Default)]
pub(crate) struct ProductionPlanEditor{
    pub(crate) open:bool,pub(crate) loaded:bool,pub(crate) dirty:bool,pub(crate) overhead_dirty:bool,
    pub(crate) kind:String,pub(crate) material:String,pub(crate) method:String,pub(crate) revision:Option<i64>,
    pub(crate) annual:String,pub(crate) hours:String,pub(crate) overhead:Option<database::OverheadRate>,
    pub(crate) labour_complete:bool,pub(crate) machine_complete:bool,pub(crate) overhead_complete:bool,
    pub(crate) overhead_fixed:String,pub(crate) overhead_element:String,pub(crate) rows:Vec<ProductionTimeRow>,
    pub(crate) elements:String,pub(crate) preview:Option<Result<database::ProductionEstimate,String>>,
}
#[derive(Debug,Clone)]
pub(crate) struct ProductionTimeRow{pub(crate) resource:i64,pub(crate) fixed:String,pub(crate) element:String}
impl ProductionPlanEditor{
    pub(crate) fn draft(&self)->Option<database::ProductionRecipe>{
        let parse=|s:&str|s.trim().parse::<i64>().ok().filter(|n|*n>=0);
        Some(database::ProductionRecipe{
            labour_complete:self.labour_complete,machine_complete:self.machine_complete,overhead_complete:self.overhead_complete,
            overhead_fixed_minutes:parse(&self.overhead_fixed)?,overhead_element_minutes:parse(&self.overhead_element)?,
            resources:self.rows.iter().map(|r|Some(database::PlannedResourceTime{resource:r.resource,fixed_minutes:parse(&r.fixed)?,element_minutes:parse(&r.element)?})).collect::<Option<Vec<_>>>()?
        })
    }
    pub(crate) fn changed(&mut self){self.dirty=true;self.preview=None;}
    pub(crate) fn overhead_input(&self)->Option<(i64,i64)>{
        let annual=database::parse_price(&self.annual)?;
        let minutes=crate::quantity(&self.hours).and_then(|v|database::proportional_cost(v,60,1000)).filter(|n|(1..=525600000).contains(n))?;
        Some((annual,minutes))
    }
}

impl ProductionState{
    pub(crate) fn manual_cost_dirty(&self)->bool{
        !self.cost_description.trim().is_empty()||!self.cost_minutes.trim().is_empty()||!self.cost_amount.trim().is_empty()
    }
    pub(crate) fn cost_draft_pending(&self)->bool{
        self.usage.dirty()||self.usage.void_pending.is_some()||self.overhead_edit||self.cost_resolution.is_some()||self.manual_cost_dirty()
    }
    pub(crate) fn reset_cost_workspace(&mut self){
        self.usage=Default::default();self.costing_id=None;self.costing=Default::default();
        self.cost_description.clear();self.cost_minutes.clear();self.cost_amount.clear();
        self.cost_resolution=None;self.cost_resolution_amount.clear();self.cost_resolution_reason.clear();
        self.overhead_edit=false;self.overhead_minutes.clear();self.overhead_reason.clear();self.overhead_rate=None;
        self.pricing_open=false;self.pricing_margin.clear();self.pricing_increment.clear();self.pricing_actual=false;
    }
}
#[cfg(test)]mod cost_draft_tests{
    use super::*;
    #[test]fn all_cost_drafts_block_navigation_until_cleared(){
        let mut p=ProductionState::default();
        assert!(!p.cost_draft_pending());
        p.overhead_edit=true;assert!(p.cost_draft_pending());p.reset_cost_workspace();
        p.cost_resolution=Some(1);assert!(p.cost_draft_pending());p.reset_cost_workspace();
        p.cost_amount="100".into();assert!(p.cost_draft_pending());p.reset_cost_workspace();
        p.usage.void_pending=Some(3);assert!(p.cost_draft_pending());p.reset_cost_workspace();
        p.usage.minutes="20".into();assert!(p.cost_draft_pending());p.reset_cost_workspace();
        assert!(!p.cost_draft_pending());
    }
}

#[derive(Default)]
pub(crate) struct CadMappingEditor{
    pub(crate) review:Option<crate::integrations::catalogue::inventory_mapping::CatalogueReview>,
    pub(crate) choices:Vec<database::CadStockChoice>,
    pub(crate) work:Option<String>,pub(crate) material:Option<String>,pub(crate) stock:Option<database::CadStockChoice>,
    pub(crate) evidence:String,pub(crate) saved:Vec<String>,pub(crate) error:String,
}
