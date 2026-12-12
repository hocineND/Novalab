use crate::auth::Role;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Page { #[default] Home, Dossiers, DigitalInbox, Dentists, Orders, Production, Catalogue, Deliveries, Invoices, Payments, Settings, Prices, Expenses, Statistics, Stock, Personnel, Accounts, Audit, MyAccount, Notifications, Agenda, About, Appearance }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(crate) enum NavGroup{Atelier}
impl NavGroup{
    pub(crate) fn bit(self)->u8{4}
    pub(crate) fn for_page(page:Page)->Option<Self>{matches!(page,Page::Orders|Page::Production|Page::Deliveries).then_some(Self::Atelier)}
}
#[derive(Debug,Default,Clone,Copy,PartialEq,Eq)]
pub(crate) enum StockTab{#[default] Products,Lots,Receipts,Suppliers,Movements}
#[derive(Debug,Clone,Copy,PartialEq)]
pub(crate) enum WorkspaceTab{Page(Page),Catalogue(u8),Stock(StockTab),Cheques,Deliveries(bool)}
impl WorkspaceTab{
    pub(crate) fn page(self)->Page{match self{Self::Page(p)=>p,Self::Catalogue(_)=>Page::Catalogue,Self::Stock(_)=>Page::Stock,Self::Cheques=>Page::Payments,Self::Deliveries(_)=>Page::Deliveries}}
    pub(crate) fn allowed(self,role:Role)->bool{
        crate::app::permissions::page_allowed(role,self.page())&&match self{
            Self::Stock(StockTab::Receipts|StockTab::Suppliers)=>role==Role::Admin,
            Self::Catalogue(n)=>n<=2,
            _=>true,
        }
    }
    pub(crate) fn label(self)->&'static str{match self{
        Self::Page(Page::Dentists)=>"Dentistes",Self::Page(Page::Prices)=>"Tarifs clients",Self::Page(Page::Personnel)=>"Équipe",Self::Page(Page::Agenda)=>"Agenda",
        Self::Page(Page::Invoices)=>"Factures",Self::Page(Page::Payments)=>"Règlements",Self::Page(Page::Expenses)=>"Dépenses",Self::Page(Page::Statistics)=>"Statistiques",
        Self::Catalogue(0)=>"Catalogue",Self::Catalogue(1)=>"Circuits",Self::Catalogue(_)=>"Référentiels et qualité",
        Self::Stock(StockTab::Products)=>"Produits",Self::Stock(StockTab::Lots)=>"Lots",Self::Stock(StockTab::Receipts)=>"Achats et réception",
        Self::Stock(StockTab::Suppliers)=>"Fournisseurs",Self::Stock(StockTab::Movements)=>"Mouvements",
        Self::Cheques=>"Chèques",Self::Deliveries(false)=>"À livrer",Self::Deliveries(true)=>"Historique",_=>"Ouvrir",
    }}
    pub(crate) fn icon(self)->&'static str{match self{
        Self::Page(Page::Dentists|Page::Personnel)=>"users",Self::Page(Page::Prices)=>"price",Self::Page(Page::Agenda)=>"calendar",
        Self::Page(Page::Invoices)=>"invoice",Self::Page(Page::Payments)=>"wallet",Self::Page(Page::Expenses)=>"expense",Self::Page(Page::Statistics)=>"chart",
        Self::Catalogue(0)=>"catalogue",Self::Catalogue(1)=>"workflow",Self::Catalogue(_)=>"check",Self::Stock(StockTab::Products)=>"stock",
        Self::Stock(StockTab::Lots)=>"layers",Self::Stock(StockTab::Receipts)=>"truck",Self::Stock(StockTab::Suppliers)=>"users",
        Self::Stock(StockTab::Movements)=>"movement",Self::Cheques=>"cheque",Self::Deliveries(false)=>"truck",Self::Deliveries(true)=>"history",_=>"open",
    }}
}
impl std::fmt::Display for WorkspaceTab{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(self.label())}}
#[derive(Debug,Default,Clone,Copy,PartialEq,Eq)]
pub(crate) enum SettingsTab{Appearance,#[default] Laboratory,Printing,Integrations,Backup,Accounts,MyAccount,Audit,Updates,About}
impl SettingsTab{
    pub(crate) const ALL:[Self;9]=[Self::Appearance,Self::Laboratory,Self::Accounts,Self::Printing,Self::Integrations,Self::Backup,Self::Updates,Self::Audit,Self::About];
    pub(crate) fn page(self)->Page{match self{
        Self::Appearance=>Page::Appearance,Self::Accounts=>Page::Accounts,Self::MyAccount=>Page::MyAccount,Self::Audit=>Page::Audit,
        Self::Updates|Self::About=>Page::About,_=>Page::Settings,
    }}
    pub(crate) fn allowed(self,role:Role)->bool{crate::app::permissions::page_allowed(role,self.page())&&(self!=Self::Updates||role==Role::Admin)}
    pub(crate) fn current(page:Page,selected:Self)->Option<Self>{
        if page==Page::MyAccount{return None;}
        if selected.page()==page{return Some(selected);}
        match page{Page::Settings=>Some(Self::Laboratory),Page::About=>Some(Self::About),_=>Self::ALL.into_iter().find(|tab|tab.page()==page)}
    }
    pub(crate) fn label(self)->&'static str{match self{
        Self::Appearance=>"Apparence",Self::Laboratory=>"Laboratoire",Self::Accounts=>"Comptes utilisateurs",Self::MyAccount=>"Mon compte",
        Self::Printing=>"Impression",Self::Integrations=>"Intégrations",Self::Backup=>"Sauvegardes",Self::Updates=>"Mises à jour",Self::Audit=>"Journal d’audit",Self::About=>"À propos",
    }}
    pub(crate) fn icon(self)->&'static str{match self{
        Self::Appearance=>"sun",Self::Laboratory=>"tooth",Self::Accounts=>"users",Self::MyAccount=>"user",Self::Printing=>"print",Self::Integrations=>"external",
        Self::Backup=>"save",Self::Updates=>"refresh",Self::Audit=>"audit",Self::About=>"info",
    }}
}
impl std::fmt::Display for SettingsTab{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(self.label())}}
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum OrderFilter { #[default] All, Overdue, Today, Ready, Delivered }
#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
pub(crate) enum StockFilter{#[default] All,Low,Empty,Expiring,Expired}
impl std::fmt::Display for StockFilter{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(match self{Self::All=>"Tous les matériaux",Self::Low=>"Stock bas",Self::Empty=>"Rupture",Self::Expiring=>"Expiration sous 30 jours",Self::Expired=>"Lots expirés"})}
}
#[derive(Debug, Clone)]
pub(crate) enum Message {
    WindowResized(f32),
    DossierPerspective(super::state::DossierPerspective), DossierDentist(i64), DossierPatient(i64), DossierPatientReference(String), DossierUnlinked, DossierOrder(i64), DossierTab(super::state::CaseTab),
    PatientSearch(String), SelectOrderPatient(i64), CreateOrderPatient, ClearOrderPatient,
    ReviewCadCatalogue, CadCatalogueReviewed(u64,Result<Option<(crate::integrations::catalogue::inventory_mapping::CatalogueReview,Vec<crate::database::CadStockChoice>)>,String>),
    CadMappingWork(String), CadMappingMaterial(String), CadMappingStock(crate::database::CadStockChoice), CadMappingEvidence(String), SaveCadMapping, ClearCadMapping,
    RequestCadLaunch(usize), ConfirmCadLaunch, CancelCadLaunch,
    InspectCadConfiguration(usize), CadConfigurationInspected(u64,Result<crate::integrations::configuration_report::Report,String>),
    DiscoverCadApps, ChooseCadExecutable, CadAppsDiscovered(u64,Result<(bool,Vec<crate::integrations::DetectedApplication>,bool,usize),String>), ClearCadApps,
    ReviewDentalDb, DentalDbReviewed(u64,Result<Option<(std::path::PathBuf,crate::integrations::dentaldb::Summary,Vec<i64>,Option<i64>)>,String>), ClearDentalDbReview,
    ExportTechnicalReference(i64), TechnicalReferenceExported(u64,Result<bool,String>),
    DentalDbOpenOrder, DentalDbUseReference, DentalDbHideReference, DentalDbPrefill(usize),
    DentalDbCase(i64), DentalDbCaseReviewed(u64,Result<crate::integrations::dentaldb::TechnicalReview,String>),
    DigitalRecoveryFinished(u64,Result<crate::digital_storage::RecoveryReport,String>),
    FocusTab(bool),
    ToggleRegistry(i64),
    HomeNewOrder,HomeOpenOrder(i64,Option<i64>,Page),HomeStock(i64),HomeInvoice(i64),
    PdfClose,PdfExpand,PdfResize(iced::widget::pane_grid::Split,f32),PdfPage(i32),PdfZoom(i32),PdfFit(bool),PdfActualSize(bool),
    PdfPrint,PdfSave,PdfShare,PdfOpen,
    OpenPrintChooser(i64,Option<i64>),ClosePrintChooser,ChoosePrintFormat(crate::pdf_viewer::PrintFormat),PreviewPrintChoice,
    PdfRendered(u64,Result<crate::pdf_viewer::Rendered,String>),PdfIoDone(u64,Result<String,String>),
    ToggleUpdateAdvanced,UpdateToken(String),StoreUpdateToken,ForgetUpdateToken,UpdateChannel(bool),CheckUpdates,UpdatesChecked(Result<Option<crate::updates::Available>,String>),DownloadUpdate,UpdateDownloaded(Result<crate::updates::Downloaded,String>),InstallUpdate, UpdatePrepared(u64,Result<std::path::PathBuf,String>),
    ToothDragStart(u8),ToothDragEnter(u8),ToothDragEnd,SelectArch(bool),
    OpenConsumption(i64),CloseConsumption,ConsumptionCode(String),LookupConsumption,ConsumptionLot(i64),ConsumptionQuantity(String),ConfirmConsumption,
    OpenProductionStep(i64,i64,String),OpenDelivery(i64),ConfirmDelivery(i64,i64),CloseProductionOrder,CloseTraceEditor,ToggleProductionDetails(i64),InspectProductionStep(i64,String),CloseProductionHistory,
    InspectOrder(i64),InspectOrderStep(i64,i64,String),CloseOrderInspection,ShowCancelledOrders,
    RequestRecordAction(crate::database::RecordAction),ConfirmRecordAction,CancelRecordAction,ShowArchivedDentists,
    EditOrderMetadata(i64),SaveOrderMetadata,CancelOrderMetadata,
    Received(String),PatientRef(String),AgreedPrice(String),DismissFeedback(u64),
    ConfirmCancelPrescription,KeepEditingPrescription,
    RepeatOrder(i64,i64),
    PickReceptionFiles, ReceptionFilesPicked(u64,Vec<std::path::PathBuf>), RemoveReceptionFile(usize),
    ToggleRxUnits,
    WorkflowKind(String),WorkflowToggle(String),WorkflowMove(usize,bool),WorkflowReset,SaveWorkflow,
    ToothRole(u8,String),ToothShade(u8,String),ToothNotes(u8,String),
    OpenPrescription(bool),EditPrescription(i64),ClosePrescription,ToggleRxAdvanced,SavePrescription,CustomKind, CustomKindText(String),CustomMaterial, CustomMaterialText(String), ApplyZirconiaPreference(bool),
    ReferenceCategory(String),ReferenceLabel(String),EditReference(i64),CancelReference,SaveReference,ReferenceActive(i64,bool),
    ToggleScan,BarcodeInput(String),ScanOrder,ExportLabel(i64),ExportNavette(i64,Option<i64>),ExportThermal(i64,Option<i64>),PrintThermal(i64,Option<i64>),ThermalWidth(u16),ThermalPrinter(String),SaveThermal,
    ToggleCalendar(crate::calendar::Target),ShiftCalendar(i32),CalendarDay(u32),CalendarToday,
    ShadeSystem(String),MaterialBrand(String),Manufacturer(String),ProductRange(String),ProductSeries(String),MaterialStructure(String),CommercialChoice(&'static str,Option<String>),Translucency(String),ManufacturingMethod(String),PrescriptionInstructions(String),
    DentistTitle(String),FirstName(String),Practice(String),DentistEmail(String),DentistPhone(String),EditDentist(i64),CancelDentistEdit,AppearanceMode(String),Accent(String),
    GenerateReference,
    RegisterLinkedRevision(i64,i64,bool), LinkedRevisionRegistered(u64,i64,Result<i64,String>),
    CompareLinkedRevision(i64,i64,bool), LinkedRevisionCompared(u64,i64,i64,Result<Option<(std::path::PathBuf,crate::digital_storage::RevisionComparison,Option<crate::digital_storage::RevisionFingerprint>,Vec<i64>)>,String>),
    OpenLinkedInBlender(i64,i64), ReviewBlenderReturn(i64,i64,crate::integrations::blender::Format), CloseBlenderReturn(i64,i64), BlenderHandoffFinished(u64,Result<Option<(crate::integrations::blender::ReturnSession,bool)>,String>),
    ShowLinkedAssets(i64), CloseLinkedAssets, LinkedCategory(Option<crate::database::AssetCategory>), ExportLinkedAsset(i64,i64), LinkedExportFinished(u64,Result<Option<std::path::PathBuf>,String>),
    PreviewDigitalAsset(i64), PreviewLinkedAsset(i64,i64), DigitalPreviewFinished(u64,Option<i64>,i64,Result<crate::digital_storage::AssetPreview,String>), CloseDigitalPreview, MeshSceneSelect(i64,i64,bool), MeshSceneOpen(i64), MeshVisible(i64,bool), MeshOpacity(i64,u8), MeshTint(i64,crate::mesh_viewer::scene::Tint), MeshIsolate(i64), MeshShowAll(bool), MeshSceneFinished(u64,i64,Vec<i64>,Result<crate::digital_storage::AssetPreview,String>), MeshExpand, MeshProjection(crate::mesh_viewer::gpu::Projection), MeshSection(crate::mesh_viewer::section::Event), MeshMeasure(crate::mesh_viewer::measurement::Event), MeshInspect(crate::mesh_viewer::inspection::Event), MeshIntegrity, MeshIntegrityFinished(u64,Result<crate::mesh_viewer::integrity::Report,String>), MeshPick(Option<i64>,i64,Option<crate::mesh_viewer::measurement::Hit>), MeshGesture(Option<i64>,i64,f32,f32,f32,bool), MeshMode(crate::mesh_viewer::gpu::DisplayMode), MeshDrag(Option<i64>,i64,f32,f32,bool), MeshWheel(Option<i64>,i64,f32), RotateMesh(i8), ZoomMesh(i8), PanMesh(i8,i8), OrientMesh(&'static str), ResetMesh,
    InboxListScrolled(f32),InboxBackToList,RequestDigitalDiscard(i64),CancelDigitalDiscard,ConfirmDigitalDiscard,
    SelectDigitalAsset(i64), DigitalTargetSearch(String),DigitalTargetsFinished(u64,String,usize,Result<(Vec<crate::database::AssetTarget>,bool),String>),MoveDigitalTarget(bool),SearchDigitalTargets,DigitalTargetPage(bool), ChooseDigitalTarget(crate::database::AssetTarget), ConfirmDigitalLink, CancelDigitalLink,
    DigitalInboxSearch(String), DigitalInboxFilter(Option<crate::database::AssetCategory>), DigitalInboxPage(bool), ClassifyInboxAsset(i64,crate::database::AssetCategory), DigitalDropInbox,
    PickCaseFiles, CaseFilesPicked(u64,i64,String,Vec<std::path::PathBuf>), DroppedCaseFile(std::path::PathBuf), CancelDigitalDrop, RemoveDigitalDrop(usize), DigitalAllowDuplicate(usize,bool),
    DigitalCategory(usize,crate::database::AssetCategory), ConfirmDigitalImport, DigitalReviewFinished(u64,Result<Vec<crate::digital_storage::ImportReviewSummary>,String>), DigitalImportFinished(u64,usize,Vec<(crate::digital_storage::ImportEntry,String)>), CaseJobFinished(u64,i64,crate::case_files::Folder,Result<(usize,Vec<String>),String>),
    OpenCaseFolder(i64,crate::case_files::Folder),
    MigrateLegacy(crate::case_files::Folder,String), LegacyMigrated(u64,i64,Result<bool,String>),
    BrowseCase(i64,crate::case_files::Folder), CaseSource(String), ImportCaseFile, RevealCaseFile(crate::case_files::Folder,String), CloseCase, RefreshCase,
    ToggleNavigation, ToggleNavGroup(NavGroup), ChooseWorkspace(WorkspaceTab), ChooseSettings(SettingsTab), ClientQuery(String), CatalogueQuery(String),
    OpenReleases, UpdateFile(String), UpdateHash(String), VerifyUpdate,
    AgendaTitle(String), AgendaDate(String), AgendaTime(String), AddAgenda, CompleteAgenda(i64,bool),
    SelectLogin(i64), OtherLogin, ForgetLogin(i64), RememberLogin(bool), LoginName(String), Password(String), Confirm(String), Login, Logout, NewName(String), NewPassword(String), NewPasswordConfirm(String), NewRole(Role), NewFirst(String), NewLast(String), NewFunction(Option<String>), NewCustomFunction(String), NewPersonnel(Option<i64>), CancelNewAccount, CreateAccount, AccountActive(i64,bool),
    ChooseProfilePhoto,ProfilePhotoChosen(u64,Result<Option<Vec<u8>>,String>),RemoveProfilePhoto,IdentityName(String),IdentityFunction(String),SubmitIdentity,ReviewIdentity(i64),ReviewNote(String),CancelReviewIdentity,DecideIdentity(bool),MarkNoticeRead(Option<i64>),
    ProfileEmail(String),ProfilePhone(String),SaveProfileContact,CancelProfileContact,
    OldPassword(String), ChangePassword(String), ChangeConfirm(String), SavePassword, DailyBackup(bool),
    CatalogueTab(u8), NewTariff, TariffReason(String), ShowTariffHistory(i64,Option<i64>), CloseTariffHistory, OpenClientTariffs(i64),
    BackupNow, BackupExternal, VerifyBackup, RecoverComplete, RecoveryFinished(u64,Result<Option<std::path::PathBuf>,String>), BackupVerified(u64,Result<Option<std::path::PathBuf>,String>), BackupFinished(u64,Result<Option<std::path::PathBuf>,String>), BackupSource(String), BackupConfirmation(String), BackupPassword(String), RestoreBackup,
    Navigate(Page), Theme, Name(String), AddDentist, Reference(String), Due(String),
    Notes(String), Dentist(i64),  Order(i64), Kind(String), Material(String),
    Teeth(String), Shade(String), Technician(String), RxPersonnel(Option<i64>), Advance(i64,String),
    EditTrace(i64), OpenQuality(i64), OpenRework(i64), QualityCheck(i64,Option<bool>), QualityAll, RetouchCheck(i64,bool), ReworkTarget(String), EditBatch(String), EditTech(String), Reason(String), SaveTrace(i64,String), Approve(i64), Rework(i64,String,String),
    StockFilter(StockFilter),ToggleStockCreate,OpenStockNotice(i64),CloseStockLot,OpenLotCase(i64),ToggleSuppliers,SelectSupplier(i64),NewSupplier,SupplierName(String),SupplierContact(String),SupplierPhone(String),SupplierEmail(String),SupplierAddress(String),SupplierRegistration(String),SupplierNotes(String),SaveSupplier,CancelSupplier,
    ToggleSupplierObligations,FilterSupplierObligations(Option<i64>),ObligationSupplier(i64),ObligationReference(String),ObligationIssued(String),ObligationDue(String),ObligationTotal(String),ObligationNote(String),SaveSupplierObligation,CancelSupplierObligationDraft,OpenSupplierPayment(i64),SupplierPaymentAmount(String),SupplierPaymentDate(String),SupplierPaymentMethod(String),SupplierPaymentReference(String),RecordSupplierPayment,CancelSupplierPayment,RequestVoidSupplierSettlement(i64),RequestVoidSupplierObligation(i64),SupplierVoidReason(String),CancelSupplierVoid,ConfirmSupplierVoid,ExportSupplierFinanceCsv,
    StartInventoryCount,InventoryCountQuantity(i64,String),InventoryCountReason(String),SaveInventoryCount,ConfirmInventoryCount,RequestCancelInventoryCount,KeepInventoryCount,CancelInventoryCount,
    ToggleStockScan,StockScanCode(String),LookupStockBarcode,ReceiptItem(Option<i64>),ReceiptName(String),ReceiptUnit(String),ReceiptThreshold(String),ReceiptBatch(String),ReceiptExpiry(String),ReceiptQuantity(String),ReceiptSupplier(String),ReceiptManufacturer(String),ReceiptPackSize(String),ReceiptPackCount(String),ReceiptPurchaseTotal(String),ReceiptDeliveryReference(String),ReceiptSupplierInvoiceReference(String),ReceiptReceivedOn(String),ReceiptPackages(bool),ConfirmStockReceipt,
    LookupProductOnline,CancelProductLookup,ProductLookupFinished(u64,Result<crate::product_lookup::Lookup,String>),UseProductCandidate(usize),
    Prepare(crate::database::Preparation), PreparationSubject(i64),PreparationPeriod(String),
    PreparationValue(&'static str,String),ReadPreparation,SavePreparation,ClosePreparation,
    ToggleResources,ResourceKind(String),ResourceName(String),ResourcePerson(Option<i64>),CreateResource,SelectResource(i64),ResourceMode(String),ResourceField(String,String),SaveResourceRate,ResourceActive(i64,bool),CancelResourceEdit,
    ToggleProductionPlan,PlanKind(String),PlanMaterial(String),PlanMethod(String),LoadProductionPlan,PlanAdd(i64),PlanRemove(usize),PlanTime(usize,bool,String),PlanComplete(String,bool),PlanOverheadTime(bool,String),PlanElements(String),PreviewProductionPlan,SaveProductionPlan,CancelProductionPlan,OverheadAnnual(String),OverheadHours(String),SaveOverheadRate,CancelOverheadRate,
    RecipePriceMargin(String),RecipePriceIncrement(String),RecipeCadQuery(String),RecipeCadSearch,RecipeCadAdd(i64),ToggleRecipe,RecipeKind(String),RecipeMaterial(String),RecipeMethod(String),LoadRecipe,RecipeQuery(String),RecipeAdd(i64),RecipeRemove(usize),RecipeQty(usize,String),RecipeWaste(usize,String),RecipePerElement(usize,bool),RecipeElements(String),PreviewRecipe,SaveRecipe,DisableRecipe,CancelRecipe,
    ProductTemplateQuery(String),UseProductTemplate(String),StartStockTemplate(String),InitialStockQuantity(String),InitialStockBatch(String),InitialStockExpiry(String),
    ProductFamily(String),ProductBrand(String),ProductLine(String),ProductReference(String),ProductManufacturer(String),ProductAttribute(String,String),
    StockName(String), StockUnit(String), StockThreshold(String), AddStockItem, CloseStockDetail,SelectStockItem(i64), LotBatch(String), LotExpiry(String), AddStockLot, SelectStockLot(i64), StockQuantity(String), StockReason(String), StockProsthesis(String), MoveStock(bool),
    StaffName(String), StaffSpecialty(String), StaffFunctionChoice(Option<String>), LinkPersonnel(i64,i64), StaffFromAccount(Option<i64>), AddStaff, StaffActive(i64,bool), AssignStaff(i64,i64),
    IssuerField(u8,String), SaveIssuer, OrganizationMode(bool), DefaultTechnician(i64), SaveOrganization,
    ExportStatement(i64), ExportInvoice(i64), InvoiceTab(u8), InvoiceDiscount(String), PreviewCustomerPayment, PaymentSelectInvoice(i64), PaymentAllowAdvance(bool), PaymentBack, PaymentCancel, PaymentKeep, PaymentDiscard, PaymentFinish, PaymentUseCredit(bool), PaymentCreditMax, PaymentRefundMode, PaymentRefundReason(String), PaymentToCustomer, OpenCustomerAccount(i64), SelectPaymentCustomer(i64), RecordCustomerPayment,
    InvoiceOrder(i64), ToggleInvoiceOrder(i64), SelectInvoiceDentist(i64), ClearInvoiceSelection, InvoiceNumber(String), IssueInvoice, ExportWorkStatement, OpenInvoice(i64),PayInvoice(i64),CloseBillingDetail, PaymentAmount(String), PaymentMethod(String), PaymentReference(String), PaymentDate(String), PaymentEvidenceChoose, PaymentEvidenceRemove, ChequeInstitution(String), ChequeSeries(String), ChequeHolder(String), ChequeIssued(String), ChequeOpen(i64), ChequeAction(String), ChequeDate(String), ChequeReason(String), ChequeConfirm, ChequeClose, MoneyMode(String),
    PriceDentist(i64), PriceItem(i64), CustomPrice(String), SavePrice, RemovePrice(i64,i64), ExpenseCategory(String), ExpenseDescription(String), ExpenseAmount(String), ExpenseDate(String), AddExpense, EditExpense(i64), SaveExpenseEdit, CancelExpenseEdit, ExportExpensesCsv, FinanceMonth(String), FinanceTab(u8), ProfitDentist(i64), ProfitOrder(i64), ExportCashflowCsv,
    History(i64), RevisedDue(String), SaveDue, Filter(OrderFilter), Refresh,
    ResolveMaterial(i64),ResolveMaterialAmount(String),ResolveMaterialReason(String),CancelMaterialResolution,SaveMaterialResolution,
    TogglePriceRecommendation,RecommendationMargin(String),RecommendationIncrement(String),RecommendationActual(bool),
    CancelManualCost,
    EditActualOverhead,ActualOverheadMinutes(String),ActualOverheadReason(String),SaveActualOverhead,CancelActualOverhead,
    UsageSelect(i64,i64),UsageMinutes(String),UsageDescription(String),RecordUsage,CancelUsage,RequestVoidUsage(i64),ConfirmVoidUsage,CancelVoidUsage,ToggleManualCost,
    LotCost(String),SaveLotCost,OpenCosting(i64),CloseCosting,CostDescription(String),CostMinutes(String),CostAmount(String),AddRecordedCost,VoidRecordedCost(i64),ReviewRecordedCost,
    EditRules(i64),CloseRules,RuleMin(String),RuleMax(String),RuleSides(String),RuleGroups(String),RulePrice(String),RuleReason(String),AddRule,RemoveRule(usize),SaveRules,
    EditTariff(i64),CancelTariff, TariffUnit(bool),TariffMaterialCost(String),TariffLabourCost(String),TariffFixedCost(String),
    ShowMoreRecords,
    Search(String), CatKind(String), CatMaterial(String), CatPrice(String), AddCatalogue, SelectCatalogue(i64), ToggleTooth(u8), ClearTeeth,
}
