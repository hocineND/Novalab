use crate::auth::Role;
use super::{Page,Message};

pub(crate) fn page_allowed(role:Role,page:Page)->bool {
    role==Role::Admin || matches!(page,Page::MyAccount|Page::Notifications|Page::About|Page::Appearance|Page::DigitalInbox) || match role {
        Role::Secretary=>matches!(page,Page::Home|Page::Dossiers|Page::Dentists|Page::Orders|Page::Deliveries|Page::Invoices|Page::Payments|Page::Agenda),
        Role::Technician=>matches!(page,Page::Home|Page::Production|Page::Stock),
        Role::Admin=>true
    }
}
pub(crate) fn allowed(role:Role,msg:&Message)->bool{
    if let Message::Navigate(page)=msg{return page_allowed(role,*page);}
    if let Message::ChooseWorkspace(tab)=msg{return tab.allowed(role);}
    if role==Role::Admin{return true;}
    match msg {
        Message::InboxBackToList|Message::RequestDigitalDiscard(_)|Message::CancelDigitalDiscard|Message::ConfirmDigitalDiscard|Message::SelectDigitalAsset(_)|Message::MoveDigitalTarget(_)|Message::SearchDigitalTargets|Message::DigitalTargetPage(_)|Message::DigitalTargetSearch(_)|Message::ChooseDigitalTarget(_)|Message::ConfirmDigitalLink|Message::CancelDigitalLink|Message::DigitalInboxSearch(_)|Message::DigitalInboxFilter(_)|Message::DigitalInboxPage(_)|Message::ClassifyInboxAsset(_,_)|Message::ShowLinkedAssets(_)|Message::CloseLinkedAssets|Message::LinkedCategory(_)|Message::ExportLinkedAsset(_,_)=>true,
        Message::AppearanceMode(_)|Message::Accent(_)|Message::ClientQuery(_)|Message::CatalogueQuery(_)|Message::OpenReleases|Message::Theme|Message::Search(_)|Message::ShowMoreRecords|Message::Refresh|Message::OldPassword(_)|Message::ChangePassword(_)|Message::ChangeConfirm(_)|Message::SavePassword|Message::ProfileEmail(_)|Message::ProfilePhone(_)|Message::SaveProfileContact|Message::CancelProfileContact|Message::ChooseProfilePhoto|Message::RemoveProfilePhoto|Message::IdentityName(_)|Message::IdentityFunction(_)|Message::SubmitIdentity|Message::MarkNoticeRead(_)=>true,
        Message::PdfClose|Message::PdfExpand|Message::PdfResize(_,_)|Message::PdfPage(_)|Message::PdfZoom(_)|Message::PdfFit(_)|Message::PdfActualSize(_)|Message::PdfPrint|Message::PdfSave|Message::PdfShare|Message::PdfOpen=>true,
        Message::OpenPrintChooser(_,_)|Message::ClosePrintChooser|Message::ChoosePrintFormat(_)|Message::PreviewPrintChoice=>true,
        Message::DossierPerspective(_)|Message::DossierPatient(_)=>role==Role::Secretary,
        Message::DossierPatientReference(_)|Message::DossierUnlinked|Message::DossierDentist(_)|Message::DossierOrder(_)|Message::DossierTab(_)=>matches!(role,Role::Secretary|Role::Technician),
        Message::DigitalDropInbox=>matches!(role,Role::Secretary|Role::Technician),
        Message::HomeNewOrder|Message::HomeInvoice(_)=>role==Role::Secretary,
        Message::HomeOpenOrder(_,_,page)=>page_allowed(role,*page)&&matches!(page,Page::Orders|Page::Production|Page::Deliveries),
        Message::HomeStock(_)=>role==Role::Technician,
        Message::ToggleRegistry(_)=>role==Role::Secretary,
        Message::ToggleScan|Message::BarcodeInput(_)|Message::ScanOrder|Message::ExportLabel(_)|Message::ExportNavette(_,_)|Message::ExportThermal(_,_)|Message::PrintThermal(_,_)=>true,
        Message::InspectOrder(_)|Message::InspectOrderStep(_,_,_)|Message::CloseOrderInspection|Message::ShowCancelledOrders=>role==Role::Secretary,
        Message::EditOrderMetadata(_)|Message::SaveOrderMetadata|Message::CancelOrderMetadata|Message::Received(_)|Message::PatientRef(_)|Message::AgreedPrice(_)=>role==Role::Secretary,
        Message::PatientSearch(_)|Message::SelectOrderPatient(_)|Message::CreateOrderPatient|Message::ClearOrderPatient=>role==Role::Secretary,
        Message::RxPersonnel(_)=>matches!(role,Role::Secretary|Role::Technician),
        Message::ConfirmCancelPrescription|Message::KeepEditingPrescription=>true,
        Message::RepeatOrder(..)|Message::OpenPrescription(true)=>role==Role::Secretary,
        Message::OpenPrescription(false)=>matches!(role,Role::Secretary|Role::Technician),
        Message::EditPrescription(_)=>role==Role::Technician,
        Message::ToothDragStart(_)|Message::ToothDragEnter(_)|Message::ToothDragEnd|Message::SelectArch(_)=>true,
        Message::ToothRole(_,_)|Message::ToothShade(_,_)|Message::ToothNotes(_,_)=>true,
        Message::ToggleRxUnits|Message::ClosePrescription|Message::ToggleRxAdvanced|Message::SavePrescription|Message::CustomKind|Message::CustomMaterial|Message::CustomKindText(_)|Message::CustomMaterialText(_)|Message::ApplyZirconiaPreference(false)=>true,
        Message::OpenConsumption(_)|Message::CloseConsumption|Message::ConsumptionCode(_)|Message::LookupConsumption|Message::ConsumptionLot(_)|Message::ConsumptionQuantity(_)|Message::ConfirmConsumption=>role==Role::Technician,
        Message::OpenProductionStep(_,_,_)|Message::Order(_)|Message::CloseProductionOrder|Message::CloseTraceEditor|Message::ToggleProductionDetails(_)|Message::InspectProductionStep(_,_)|Message::CloseProductionHistory=>role==Role::Technician,
        Message::ToggleCalendar(target)=>match target{crate::calendar::Target::Order|crate::calendar::Target::Reception|crate::calendar::Target::Agenda=>role==Role::Secretary,crate::calendar::Target::Revision=>false},
        Message::ShiftCalendar(_)|Message::CalendarDay(_)|Message::CalendarToday=>role==Role::Secretary,
        Message::MigrateLegacy(..)|Message::OpenCaseFolder(_,_)|Message::BrowseCase(_,_)|Message::CaseSource(_)|Message::ImportCaseFile|Message::RevealCaseFile(..)|Message::CloseCase|Message::RefreshCase=>matches!(role,Role::Technician|Role::Secretary),
        Message::AgendaTitle(_)|Message::AgendaDate(_)|Message::AgendaTime(_)|Message::AddAgenda|Message::CompleteAgenda(_,_)|Message::DentistTitle(_)|Message::FirstName(_)|Message::Practice(_)|Message::DentistEmail(_)|Message::DentistPhone(_)|Message::EditDentist(_)|Message::CancelDentistEdit|Message::GenerateReference|Message::Name(_)|Message::AddDentist|Message::Reference(_)|Message::Due(_)|Message::Notes(_)|Message::Dentist(_)|Message::Filter(_)|Message::InvoiceOrder(_)|Message::ToggleInvoiceOrder(_)|Message::SelectInvoiceDentist(_)|Message::ClearInvoiceSelection|Message::InvoiceNumber(_)|Message::IssueInvoice|Message::ExportWorkStatement|Message::OpenInvoice(_)|Message::PayInvoice(_)|Message::CloseBillingDetail|Message::PaymentAmount(_)|Message::PaymentMethod(_)|Message::PaymentReference(_)|Message::PaymentDate(_)|Message::PaymentEvidenceChoose|Message::PaymentEvidenceRemove|Message::ChequeInstitution(_)|Message::ChequeSeries(_)|Message::ChequeHolder(_)|Message::ChequeIssued(_)|Message::ChequeAction(_)|Message::ChequeDate(_)|Message::ChequeReason(_)|Message::ChequeConfirm|Message::ChequeClose|Message::ChequeOpen(_)|Message::InvoiceTab(_)|Message::InvoiceDiscount(_)|Message::PaymentSelectInvoice(_)|Message::PaymentAllowAdvance(_)|Message::PaymentBack|Message::PaymentCancel|Message::PaymentKeep|Message::PaymentDiscard|Message::PaymentFinish|Message::PaymentUseCredit(_)|Message::PaymentCreditMax|Message::PaymentRefundMode|Message::PaymentRefundReason(_)|Message::PaymentToCustomer|Message::PreviewCustomerPayment|Message::OpenCustomerAccount(_)|Message::SelectPaymentCustomer(_)|Message::RecordCustomerPayment|Message::ExportStatement(_)|Message::ExportInvoice(_)=>role==Role::Secretary,
        Message::ShadeSystem(_)|Message::MaterialBrand(_)|Message::Manufacturer(_)|Message::ProductRange(_)|Message::ProductSeries(_)|Message::MaterialStructure(_)|Message::CommercialChoice(..)|Message::Translucency(_)|Message::ManufacturingMethod(_)|Message::PrescriptionInstructions(_)|Message::Kind(_)|Message::Material(_)|Message::Teeth(_)|Message::Shade(_)|Message::Technician(_)|Message::Advance(_,_)|Message::EditTrace(_)|Message::OpenQuality(_)|Message::OpenRework(_)|Message::QualityCheck(_,_)|Message::QualityAll|Message::RetouchCheck(_,_)|Message::ReworkTarget(_)|Message::EditBatch(_)|Message::EditTech(_)|Message::Reason(_)|Message::SaveTrace(_,_)|Message::Approve(_)|Message::Rework(_,_,_)|Message::AssignStaff(_,_)|Message::History(_)|Message::SelectCatalogue(_)|Message::ToggleTooth(_)|Message::ClearTeeth|Message::StockFilter(_)|Message::CloseStockLot|Message::OpenStockNotice(_)|Message::CloseStockDetail|Message::SelectStockItem(_)|Message::SelectStockLot(_)|Message::StockQuantity(_)|Message::StockReason(_)|Message::StockProsthesis(_)|Message::MoveStock(false)=>role==Role::Technician || (role==Role::Secretary && matches!(msg,Message::ShadeSystem(_)|Message::MaterialBrand(_)|Message::Manufacturer(_)|Message::ProductRange(_)|Message::ProductSeries(_)|Message::MaterialStructure(_)|Message::CommercialChoice(..)|Message::Translucency(_)|Message::ManufacturingMethod(_)|Message::PrescriptionInstructions(_)|Message::Kind(_)|Message::Material(_)|Message::Teeth(_)|Message::Shade(_)|Message::Technician(_)|Message::ToggleTooth(_)|Message::ClearTeeth)),
        _=>false
    }
}

pub(crate) fn audit_action(msg:&Message)->&'static str {
    match msg{
        Message::AddAgenda=>"Événement créé",Message::CompleteAgenda(_,_)=>"État agenda modifié",Message::AddStaff=>"Personnel créé",Message::StaffActive(_,_)=>"Statut personnel modifié",Message::AssignStaff(_,_)=>"Affectation technicien",
        Message::AddStockItem=>"Article créé",Message::AddStockLot=>"Lot créé",Message::MoveStock(_)=>"Mouvement stock",
        Message::SavePrice=>"Tarif client enregistré",Message::RemovePrice(_,_)=>"Tarif client retiré",Message::AddExpense=>"Dépense enregistrée",Message::SaveExpenseEdit=>"Dépense corrigée",
        Message::IssueInvoice=>"Facture créée",Message::RecordCustomerPayment=>"Règlement enregistré",Message::MoneyMode(_)=>"Affichage monétaire modifié",
        Message::SaveWorkflow=>"Circuit de production enregistré",Message::SaveReference=>"Référentiel dentaire enregistré",Message::ReferenceActive(_,_)=>"Statut du référentiel modifié",Message::AddDentist=>"Dentiste créé",Message::AddCatalogue=>"Prestation créée",
        Message::SaveDue=>"Échéance modifiée",Message::SaveTrace(_,_)=>"Traçabilité modifiée",Message::Approve(_)=>"Contrôle qualité validé",Message::Rework(_,_,_)=>"Retouche",Message::Advance(_,_)=>"Étape avancée",_=>"Opération"
    }
}

 // Scope checks complement roles; draft-only messages cannot authorize writes.
pub(crate) fn workspace_allowed(page:Page,msg:&Message)->bool{
    match msg{
        Message::ShowLinkedAssets(_)|Message::CloseLinkedAssets|Message::LinkedCategory(_)|Message::ExportLinkedAsset(_,_)=>matches!(page,Page::Orders|Page::Production|Page::Dossiers|Page::Deliveries),
        Message::InboxBackToList|Message::RequestDigitalDiscard(_)|Message::CancelDigitalDiscard|Message::ConfirmDigitalDiscard|Message::SelectDigitalAsset(_)|Message::ConfirmDigitalLink|Message::CancelDigitalLink|Message::DigitalInboxSearch(_)|Message::DigitalInboxFilter(_)|Message::DigitalInboxPage(_)|Message::ClassifyInboxAsset(_,_)=>page==Page::DigitalInbox,
        Message::DossierPerspective(_)|Message::DossierDentist(_)|Message::DossierPatient(_)|Message::DossierPatientReference(_)|Message::DossierUnlinked|Message::DossierOrder(_)=>page==Page::Dossiers,
        Message::DigitalDropInbox=>matches!(page,Page::Orders|Page::Dossiers|Page::Production|Page::Deliveries|Page::DigitalInbox),
        Message::MoveDigitalTarget(_)|Message::SearchDigitalTargets|Message::DigitalTargetPage(_)|Message::DigitalTargetSearch(_)|Message::ChooseDigitalTarget(_)=>matches!(page,Page::DigitalInbox|Page::Orders|Page::Dossiers|Page::Production|Page::Deliveries),
        Message::PatientSearch(_)|Message::SelectOrderPatient(_)|Message::CreateOrderPatient|Message::ClearOrderPatient=>page==Page::Orders,
        Message::DossierTab(_)=>matches!(page,Page::Orders|Page::Dossiers|Page::Production|Page::Deliveries),
        Message::RepeatOrder(..)=>page==Page::Orders,
        Message::ShowMoreRecords=>matches!(page,Page::Orders|Page::Production|Page::Deliveries|Page::Stock|Page::Invoices|Page::Payments),
        Message::HomeNewOrder|Message::HomeOpenOrder(_,_,_)|Message::HomeStock(_)|Message::HomeInvoice(_)=>page==Page::Home,
        Message::ToggleRegistry(_)=>matches!(page,Page::Dentists|Page::Personnel|Page::Accounts|Page::Catalogue),
        Message::ToggleScan|Message::BarcodeInput(_)|Message::ScanOrder=>matches!(page,Page::Home|Page::Orders|Page::Production|Page::Deliveries),
        Message::ResolveMaterial(_)|Message::ResolveMaterialAmount(_)|Message::ResolveMaterialReason(_)|Message::CancelMaterialResolution|Message::SaveMaterialResolution=>page==Page::Production,
        Message::CancelManualCost=>page==Page::Production,
        Message::TogglePriceRecommendation|Message::RecommendationMargin(_)|Message::RecommendationIncrement(_)|Message::RecommendationActual(_)=>page==Page::Production,
        Message::EditActualOverhead|Message::ActualOverheadMinutes(_)|Message::ActualOverheadReason(_)|Message::SaveActualOverhead|Message::CancelActualOverhead=>page==Page::Production,
        Message::UsageSelect(_,_)|Message::UsageMinutes(_)|Message::UsageDescription(_)|Message::RecordUsage|Message::CancelUsage|Message::RequestVoidUsage(_)|Message::ConfirmVoidUsage|Message::CancelVoidUsage|Message::ToggleManualCost=>page==Page::Production,
        Message::SaveTrace(_,_)|Message::Approve(_)|Message::Rework(_,_,_)|Message::Advance(_,_)|Message::AssignStaff(_,_)|Message::SaveDue|Message::EditTrace(_)|Message::OpenQuality(_)|Message::OpenRework(_)|Message::History(_)|Message::InspectProductionStep(_,_)|Message::CloseProductionHistory|Message::OpenCosting(_)|Message::AddRecordedCost|Message::VoidRecordedCost(_)|Message::ReviewRecordedCost=>page==Page::Production,
        Message::OpenConsumption(_)|Message::CloseConsumption|Message::ConsumptionCode(_)|Message::LookupConsumption|Message::ConsumptionLot(_)|Message::ConsumptionQuantity(_)|Message::ConfirmConsumption=>page==Page::Production,
        Message::OpenProductionStep(_,_,_)|Message::OpenDelivery(_)=>page==Page::Production,
        Message::ConfirmDelivery(_,_)=>page==Page::Deliveries,
        Message::OpenStockNotice(_)=>page==Page::Notifications,
        Message::OpenLotCase(_)=>page==Page::Stock,
        Message::StartInventoryCount|Message::InventoryCountQuantity(_,_)|Message::InventoryCountReason(_)|Message::SaveInventoryCount|Message::ConfirmInventoryCount|Message::RequestCancelInventoryCount|Message::KeepInventoryCount|Message::CancelInventoryCount=>page==Page::Stock,
        Message::ReceiptDeliveryReference(_)|Message::ReceiptSupplierInvoiceReference(_)|Message::ReceiptReceivedOn(_)=>page==Page::Stock,
        Message::OpenPrintChooser(_,_)|Message::ClosePrintChooser|Message::ChoosePrintFormat(_)|Message::PreviewPrintChoice=>matches!(page,Page::Orders|Page::Production|Page::Deliveries),
        Message::ExportNavette(_,_)|Message::ExportThermal(_,_)=>matches!(page,Page::Orders|Page::Production|Page::Deliveries),
        Message::PrintThermal(_,_)=>matches!(page,Page::Home|Page::Orders|Page::Production),
        Message::ThermalWidth(_)|Message::ThermalPrinter(_)|Message::SaveThermal=>page==Page::Settings,
        Message::ToggleProductionPlan|Message::PlanKind(_)|Message::PlanMaterial(_)|Message::PlanMethod(_)|Message::LoadProductionPlan|Message::PlanAdd(_)|Message::PlanRemove(_)|Message::PlanTime(_,_,_)|Message::PlanComplete(_,_)|Message::PlanOverheadTime(_,_)|Message::PlanElements(_)|Message::PreviewProductionPlan|Message::SaveProductionPlan|Message::CancelProductionPlan|Message::OverheadAnnual(_)|Message::OverheadHours(_)|Message::SaveOverheadRate|Message::CancelOverheadRate=>page==Page::Stock,
        Message::RecipePriceMargin(_)|Message::RecipePriceIncrement(_)|Message::RecipeCadQuery(_)|Message::RecipeCadSearch|Message::RecipeCadAdd(_)|Message::ToggleRecipe|Message::RecipeKind(_)|Message::RecipeMaterial(_)|Message::RecipeMethod(_)|Message::LoadRecipe|Message::RecipeQuery(_)|Message::RecipeAdd(_)|Message::RecipeRemove(_)|Message::RecipeQty(_,_)|Message::RecipeWaste(_,_)|Message::RecipePerElement(_,_)|Message::RecipeElements(_)|Message::PreviewRecipe|Message::SaveRecipe|Message::DisableRecipe|Message::CancelRecipe|Message::ProductTemplateQuery(_)|Message::UseProductTemplate(_)|Message::ProductFamily(_)|Message::ProductBrand(_)|Message::ProductLine(_)|Message::ProductReference(_)|Message::ProductManufacturer(_)|Message::ProductAttribute(_,_)|Message::ToggleSuppliers|Message::SelectSupplier(_)|Message::NewSupplier|Message::SupplierName(_)|Message::SupplierContact(_)|Message::SupplierPhone(_)|Message::SupplierEmail(_)|Message::SupplierAddress(_)|Message::SupplierRegistration(_)|Message::SupplierNotes(_)|Message::SaveSupplier|Message::CancelSupplier|Message::ToggleSupplierObligations|Message::FilterSupplierObligations(_)|Message::ObligationSupplier(_)|Message::ObligationReference(_)|Message::ObligationIssued(_)|Message::ObligationDue(_)|Message::ObligationTotal(_)|Message::ObligationNote(_)|Message::SaveSupplierObligation|Message::CancelSupplierObligationDraft|Message::OpenSupplierPayment(_)|Message::SupplierPaymentAmount(_)|Message::SupplierPaymentDate(_)|Message::SupplierPaymentMethod(_)|Message::SupplierPaymentReference(_)|Message::RecordSupplierPayment|Message::CancelSupplierPayment|Message::RequestVoidSupplierSettlement(_)|Message::RequestVoidSupplierObligation(_)|Message::SupplierVoidReason(_)|Message::CancelSupplierVoid|Message::ConfirmSupplierVoid|Message::StockFilter(_)|Message::ToggleStockCreate|Message::CloseStockLot|Message::ToggleStockScan|Message::StockScanCode(_)|Message::LookupStockBarcode|Message::ReceiptItem(_)|Message::ReceiptName(_)|Message::ReceiptUnit(_)|Message::ReceiptThreshold(_)|Message::ReceiptBatch(_)|Message::ReceiptExpiry(_)|Message::ReceiptQuantity(_)|Message::ReceiptSupplier(_)|Message::ReceiptManufacturer(_)|Message::ReceiptPackSize(_)|Message::ReceiptPackCount(_)|Message::ReceiptPurchaseTotal(_)|Message::ReceiptPackages(_)|Message::ConfirmStockReceipt|Message::AddStockItem|Message::AddStockLot|Message::MoveStock(_)|Message::SaveLotCost=>page==Page::Stock,
        Message::Prepare(kind)=>if kind.personnel(){page==Page::Personnel}else{page==Page::Statistics},
        Message::PreparationSubject(_)|Message::PreparationPeriod(_)|Message::PreparationValue(..)|Message::ReadPreparation|Message::SavePreparation|Message::ClosePreparation=>matches!(page,Page::Personnel|Page::Statistics),
        Message::ToggleResources|Message::ResourceKind(_)|Message::ResourceName(_)|Message::ResourcePerson(_)|Message::CreateResource|Message::SelectResource(_)|Message::ResourceMode(_)|Message::ResourceField(_,_)|Message::SaveResourceRate|Message::ResourceActive(_,_)|Message::CancelResourceEdit=>page==Page::Personnel,
        Message::AddStaff|Message::StaffActive(_,_)|Message::StaffFromAccount(_)=>page==Page::Personnel,
        Message::LinkPersonnel(_,_)=>matches!(page,Page::Personnel|Page::Accounts),
        Message::SavePrice|Message::RemovePrice(_,_)=>page==Page::Prices,
        Message::EditRules(_)|Message::CloseRules|Message::RuleMin(_)|Message::RuleMax(_)|Message::RuleSides(_)|Message::RuleGroups(_)|Message::RulePrice(_)|Message::RuleReason(_)|Message::AddRule|Message::RemoveRule(_)|Message::SaveRules=>page==Page::Catalogue,
        Message::AddCatalogue|Message::SaveWorkflow|Message::SaveReference|Message::ReferenceActive(_,_)=>page==Page::Catalogue,
        Message::AddDentist=>page==Page::Dentists,
        Message::InspectOrderStep(_,_,_)=>page==Page::Orders,
        Message::ConfirmCancelPrescription|Message::KeepEditingPrescription|Message::ApplyZirconiaPreference(_)=>matches!(page,Page::Dossiers|Page::Orders|Page::Production),
        Message::AddAgenda|Message::CompleteAgenda(_,_)=>page==Page::Agenda,
        Message::AddExpense=>page==Page::Expenses,
        Message::EditExpense(_)|Message::SaveExpenseEdit|Message::CancelExpenseEdit|Message::ExportExpensesCsv=>page==Page::Expenses,
        Message::ExportSupplierFinanceCsv=>page==Page::Stock,
        Message::ExportCashflowCsv=>page==Page::Statistics,
        Message::IssueInvoice|Message::ExportWorkStatement=>page==Page::Invoices,
        Message::ExportStatement(_)=>page==Page::Payments,
        Message::ChequeOpen(_)=>matches!(page,Page::Home|Page::Payments),
        Message::PaymentDate(_)|Message::PaymentEvidenceChoose|Message::PaymentEvidenceRemove|Message::ChequeInstitution(_)|Message::ChequeSeries(_)|Message::ChequeHolder(_)|Message::ChequeIssued(_)|Message::ChequeAction(_)|Message::ChequeDate(_)|Message::ChequeReason(_)|Message::ChequeConfirm|Message::ChequeClose|Message::RecordCustomerPayment|Message::PaymentSelectInvoice(_)|Message::PaymentAllowAdvance(_)|Message::PaymentBack|Message::PaymentCancel|Message::PaymentKeep|Message::PaymentDiscard|Message::PaymentFinish|Message::PaymentUseCredit(_)|Message::PaymentCreditMax|Message::PaymentRefundMode|Message::PaymentRefundReason(_)|Message::PaymentToCustomer|Message::PreviewCustomerPayment=>page==Page::Payments,
        Message::SaveIssuer|Message::SaveOrganization|Message::RestoreBackup|Message::BackupNow|Message::BackupExternal|Message::VerifyBackup|Message::RecoverComplete=>page==Page::Settings,
        Message::CreateAccount|Message::AccountActive(_,_)|Message::NewName(_)|Message::NewPassword(_)|Message::NewPasswordConfirm(_)|Message::NewRole(_)|Message::NewFirst(_)|Message::NewLast(_)|Message::NewFunction(_)|Message::NewCustomFunction(_)|Message::NewPersonnel(_)|Message::CancelNewAccount=>page==Page::Accounts,
        Message::SavePassword|Message::OldPassword(_)|Message::ChangePassword(_)|Message::ChangeConfirm(_)|Message::ProfileEmail(_)|Message::ProfilePhone(_)|Message::SaveProfileContact|Message::CancelProfileContact|Message::ChooseProfilePhoto|Message::RemoveProfilePhoto|Message::IdentityName(_)|Message::IdentityFunction(_)|Message::SubmitIdentity=>page==Page::MyAccount,
        Message::MarkNoticeRead(_)|Message::ReviewIdentity(_)|Message::ReviewNote(_)|Message::CancelReviewIdentity|Message::DecideIdentity(_)=>page==Page::Notifications,
        _=>true,
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn roles_and_workspaces(){
        assert!(!page_allowed(Role::Technician,Page::Dossiers));
        assert!(page_allowed(Role::Technician,Page::DigitalInbox));
        assert!(!allowed(Role::Technician,&Message::ExportInvoice(1)));
        assert!(!allowed(Role::Technician,&Message::ExportStatement(1)));
        assert!(allowed(Role::Secretary,&Message::ExportStatement(1)));
        assert!(workspace_allowed(Page::Payments,&Message::ExportStatement(1)));
        assert!(!workspace_allowed(Page::Production,&Message::ExportStatement(1)));
        assert!(!allowed(Role::Secretary,&Message::Advance(1,"reception".into())));
        assert!(!allowed(Role::Technician,&Message::SavePrice));
        assert!(allowed(Role::Secretary,&Message::RecordCustomerPayment));
        assert!(allowed(Role::Technician,&Message::AssignStaff(1,2)));
        assert!(allowed(Role::Secretary,&Message::OpenPrintChooser(1,None)));
        assert!(workspace_allowed(Page::Deliveries,&Message::OpenPrintChooser(1,None)));
        assert!(!workspace_allowed(Page::Settings,&Message::OpenPrintChooser(1,None)));
        assert!(!workspace_allowed(Page::Orders,&Message::Advance(1,"reception".into())));
        assert!(workspace_allowed(Page::Production,&Message::Advance(1,"reception".into())));
        assert!(!workspace_allowed(Page::Invoices,&Message::RecordCustomerPayment));
        assert!(workspace_allowed(Page::Payments,&Message::RecordCustomerPayment));
        assert!(!workspace_allowed(Page::Home,&Message::RestoreBackup));
        assert!(allowed(Role::Technician,&Message::SaveProfileContact));
        assert!(allowed(Role::Secretary,&Message::SaveProfileContact));
        assert!(workspace_allowed(Page::MyAccount,&Message::SaveProfileContact));
        assert!(!workspace_allowed(Page::Accounts,&Message::SaveProfileContact));
    }
}
