use crate::auth::Role;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Page { #[default] Home, Dentists, Orders, Production, Catalogue, Deliveries, Invoices, Payments, Settings, Prices, Expenses, Statistics, Stock, Personnel, Accounts, Audit, MyAccount, Notifications, Agenda, About, Appearance }
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum OrderFilter { #[default] All, Overdue, Today, Ready, Delivered }
#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
pub(crate) enum StockFilter{#[default] All,Low,Empty,Expiring,Expired}
impl std::fmt::Display for StockFilter{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(match self{Self::All=>"Tous les matériaux",Self::Low=>"Stock bas",Self::Empty=>"Rupture",Self::Expiring=>"Expiration sous 30 jours",Self::Expired=>"Lots expirés"})}
}
#[derive(Debug, Clone)]
pub(crate) enum Message {
    FocusTab(bool),
    ToggleRegistry(i64),
    HomeNewOrder,HomeOpenOrder(i64,Option<i64>,Page),HomeStock(i64),HomeInvoice(i64),
    PdfClose,PdfExpand,PdfResize(iced::widget::pane_grid::Split,f32),PdfPage(i32),PdfZoom(i32),PdfFit(bool),PdfActualSize(bool),
    PdfPrint,PdfSave,PdfShare,PdfOpen,
    PdfRendered(u64,Result<crate::pdf_viewer::Rendered,String>),PdfIoDone(u64,Result<String,String>),
    ToggleUpdateAdvanced,UpdateToken(String),StoreUpdateToken,ForgetUpdateToken,UpdateChannel(bool),CheckUpdates,UpdatesChecked(Result<Option<crate::updates::Available>,String>),DownloadUpdate,UpdateDownloaded(Result<crate::updates::Downloaded,String>),InstallUpdate,
    ToothDragStart(u8),ToothDragEnter(u8),ToothDragEnd,SelectArch(bool),
    OpenConsumption(i64),CloseConsumption,ConsumptionCode(String),LookupConsumption,ConsumptionLot(i64),ConsumptionQuantity(String),ConfirmConsumption,
    OpenProductionStep(i64,i64,String),OpenDelivery(i64),ConfirmDelivery(i64,i64),CloseProductionOrder,CloseTraceEditor,ToggleProductionDetails(i64),InspectProductionStep(i64,String),CloseProductionHistory,
    InspectOrder(i64),InspectOrderStep(i64,i64,String),CloseOrderInspection,ShowCancelledOrders,
    RequestRecordAction(crate::database::RecordAction),ConfirmRecordAction,CancelRecordAction,ShowArchivedDentists,
    EditOrderMetadata(i64),SaveOrderMetadata,CancelOrderMetadata,DuplicateOrder(i64),
    Received(String),PatientRef(String),AgreedPrice(String),ExportWorkOrder(i64),
    QueuePrescription,RemoveQueuedPrescription(usize),EditQueuedPrescription(usize),
    ToggleRxUnits,
    WorkflowKind(String),WorkflowToggle(String),WorkflowMove(usize,bool),WorkflowReset,SaveWorkflow,
    ToothRole(u8,String),ToothShade(u8,String),ToothNotes(u8,String),
    OpenPrescription(bool),EditPrescription(i64),ClosePrescription,ToggleRxAdvanced,ReviewPrescription,BackPrescription,SavePrescription,CustomKind,CustomMaterial,
    ReferenceCategory(String),ReferenceLabel(String),EditReference(i64),CancelReference,SaveReference,ReferenceActive(i64,bool),
    ToggleScan,BarcodeInput(String),ScanOrder,ExportLabel(i64),ExportNavette(i64,Option<i64>),ExportThermal(i64,Option<i64>),PrintThermal(i64,Option<i64>),ThermalWidth(u16),ThermalPrinter(String),SaveThermal,
    ToggleCalendar(crate::calendar::Target),ShiftCalendar(i32),CalendarDay(u32),CalendarToday,
    ShadeSystem(String),MaterialBrand(String),Manufacturer(String),Translucency(String),ManufacturingMethod(String),PrescriptionInstructions(String),
    DentistTitle(String),FirstName(String),Practice(String),DentistEmail(String),DentistPhone(String),EditDentist(i64),CancelDentistEdit,AppearanceMode(String),Accent(String),
    GenerateReference,
    PickCaseFiles, DroppedCaseFile(std::path::PathBuf), CaseJobFinished(u64,i64,crate::case_files::Folder,Result<(usize,Vec<String>),String>),
    OpenCaseFolder(i64,crate::case_files::Folder),
    BrowseCase(i64,crate::case_files::Folder), CaseSource(String), ImportCaseFile, RevealCaseFile(String), CloseCase, RefreshCase,
    ToggleNavigation, ClientQuery(String), CatalogueQuery(String),
    OpenReleases, UpdateFile(String), UpdateHash(String), VerifyUpdate,
    AgendaTitle(String), AgendaDate(String), AgendaTime(String), AddAgenda, CompleteAgenda(i64,bool),
    SelectLogin(i64), OtherLogin, ForgetLogin(i64), RememberLogin(bool), LoginName(String), Password(String), Confirm(String), Login, Logout, NewName(String), NewPassword(String), NewPasswordConfirm(String), NewRole(Role), NewFirst(String), NewLast(String), NewFunction(Option<String>), NewCustomFunction(String), NewPersonnel(Option<i64>), CancelNewAccount, CreateAccount, AccountActive(i64,bool),
    ChooseProfilePhoto,ProfilePhotoChosen(u64,Result<Option<Vec<u8>>,String>),RemoveProfilePhoto,IdentityName(String),IdentityFunction(String),SubmitIdentity,ReviewIdentity(i64),ReviewNote(String),CancelReviewIdentity,DecideIdentity(bool),MarkNoticeRead(Option<i64>),
    ProfileEmail(String),ProfilePhone(String),SaveProfileContact,CancelProfileContact,
    OldPassword(String), ChangePassword(String), ChangeConfirm(String), SavePassword, DailyBackup(bool),
    CatalogueTab(u8), NewTariff, TariffReason(String), ShowTariffHistory(i64,Option<i64>), CloseTariffHistory, OpenClientTariffs(i64),
    BackupNow, BackupFinished(u64,Result<Option<std::path::PathBuf>,String>), BackupSource(String), BackupConfirmation(String), BackupPassword(String), RestoreBackup,
    Navigate(Page), Theme, Name(String), AddDentist, Reference(String), Due(String),
    Notes(String), Dentist(i64), AddOrder, Order(i64), Kind(String), Material(String),
    Teeth(String), Shade(String), Technician(String), RxPersonnel(Option<i64>), Advance(i64,String),
    EditTrace(i64), OpenQuality(i64), OpenRework(i64), QualityCheck(i64,Option<bool>), QualityAll, RetouchCheck(i64,bool), ReworkTarget(String), EditBatch(String), EditTech(String), Reason(String), SaveTrace(i64,String), Approve(i64), Rework(i64,String,String),
    StockFilter(StockFilter),ToggleStockCreate,OpenStockNotice(i64),CloseStockLot,OpenLotCase(i64),
    ToggleStockScan,StockScanCode(String),LookupStockBarcode,ReceiptItem(Option<i64>),ReceiptName(String),ReceiptUnit(String),ReceiptThreshold(String),ReceiptBatch(String),ReceiptExpiry(String),ReceiptQuantity(String),ReceiptSupplier(String),ReceiptManufacturer(String),ReceiptPackSize(String),ReceiptPackCount(String),ReceiptPurchaseTotal(String),ReceiptPackages(bool),ConfirmStockReceipt,
    LookupProductOnline,CancelProductLookup,ProductLookupFinished(u64,Result<crate::product_lookup::Lookup,String>),UseProductCandidate(usize),
    ToggleResources,ResourceKind(String),ResourceName(String),ResourcePerson(Option<i64>),CreateResource,SelectResource(i64),ResourceMode(String),ResourceField(String,String),SaveResourceRate,ResourceActive(i64,bool),CancelResourceEdit,
    ToggleRecipe,RecipeKind(String),RecipeMaterial(String),RecipeMethod(String),LoadRecipe,RecipeQuery(String),RecipeAdd(i64),RecipeRemove(usize),RecipeQty(usize,String),RecipeWaste(usize,String),RecipePerElement(usize,bool),RecipeElements(String),PreviewRecipe,SaveRecipe,DisableRecipe,CancelRecipe,
    ProductTemplateQuery(String),UseProductTemplate(String),
    ProductFamily(String),ProductBrand(String),ProductLine(String),ProductReference(String),ProductManufacturer(String),ProductAttribute(String,String),
    StockName(String), StockUnit(String), StockThreshold(String), AddStockItem, CloseStockDetail,SelectStockItem(i64), LotBatch(String), LotExpiry(String), AddStockLot, SelectStockLot(i64), StockQuantity(String), StockReason(String), StockProsthesis(String), MoveStock(bool),
    StaffName(String), StaffSpecialty(String), StaffFunctionChoice(Option<String>), LinkPersonnel(i64,i64), StaffFromAccount(Option<i64>), AddStaff, StaffActive(i64,bool), AssignStaff(i64,i64),
    IssuerField(u8,String), SaveIssuer, OrganizationMode(bool), DefaultTechnician(i64), SaveOrganization,
    ExportInvoice(i64), InvoiceTab(u8), InvoiceDiscount(String), PreviewCustomerPayment, PaymentSelectInvoice(i64), PaymentAllowAdvance(bool), PaymentBack, PaymentCancel, PaymentKeep, PaymentDiscard, PaymentFinish, PaymentUseCredit(bool), PaymentCreditMax, PaymentRefundMode, PaymentRefundReason(String), PaymentToCustomer, OpenCustomerAccount(i64), SelectPaymentCustomer(i64), RecordCustomerPayment,
    InvoiceOrder(i64), ToggleInvoiceOrder(i64), SelectInvoiceDentist(i64), ClearInvoiceSelection, InvoiceNumber(String), IssueInvoice, OpenInvoice(i64),PayInvoice(i64),CloseBillingDetail, PaymentAmount(String), PaymentMethod(String), PaymentReference(String), PaymentDate(String), PaymentEvidenceChoose, PaymentEvidenceRemove, ChequeInstitution(String), ChequeSeries(String), ChequeHolder(String), ChequeIssued(String), ChequeOpen(i64), ChequeAction(String), ChequeDate(String), ChequeReason(String), ChequeConfirm, ChequeClose, MoneyMode(String),
    PriceDentist(i64), PriceItem(i64), CustomPrice(String), SavePrice, RemovePrice(i64,i64), ExpenseCategory(String), ExpenseDescription(String), ExpenseAmount(String), ExpenseDate(String), AddExpense, FinanceMonth(String), FinanceTab(u8), ProfitDentist(i64), ProfitOrder(i64),
    History(i64), RevisedDue(String), SaveDue, Filter(OrderFilter), Refresh,
    ResolveMaterial(i64),ResolveMaterialAmount(String),ResolveMaterialReason(String),CancelMaterialResolution,SaveMaterialResolution,
    LotCost(String),SaveLotCost,OpenCosting(i64),CloseCosting,CostDescription(String),CostMinutes(String),CostAmount(String),AddRecordedCost,VoidRecordedCost(i64),ReviewRecordedCost,
    EditRules(i64),CloseRules,RuleMin(String),RuleMax(String),RuleSides(String),RuleGroups(String),RulePrice(String),RuleReason(String),AddRule,RemoveRule(usize),SaveRules,
    EditTariff(i64),CancelTariff, TariffUnit(bool),TariffMaterialCost(String),TariffLabourCost(String),TariffFixedCost(String),
    Search(String), CatKind(String), CatMaterial(String), CatPrice(String), AddCatalogue, SelectCatalogue(i64), ToggleTooth(u8), ClearTeeth,
}
