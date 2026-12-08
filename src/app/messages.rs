use crate::{auth::Role,migration};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Page { #[default] Home, Dentists, Orders, Production, Catalogue, Deliveries, Invoices, Payments, Settings, Prices, Expenses, Statistics, Stock, Personnel, Accounts, Audit, MyAccount, Agenda, About, Appearance }
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum OrderFilter { #[default] All, Overdue, Today, Ready, Delivered }
#[derive(Debug, Clone)]
pub(crate) enum Message {
    FocusTab(bool),
    ToggleUpdateAdvanced,UpdateToken(String),StoreUpdateToken,ForgetUpdateToken,UpdateChannel(bool),CheckUpdates,UpdatesChecked(Result<Option<crate::updates::Available>,String>),DownloadUpdate,UpdateDownloaded(Result<crate::updates::Downloaded,String>),InstallUpdate,
    ToothDragStart(u8),ToothDragEnter(u8),ToothDragEnd,SelectArch(bool),
    CloseProductionOrder,CloseTraceEditor,
    InspectOrder(i64),CloseOrderInspection,ShowCancelledOrders,
    RequestRecordAction(crate::database::RecordAction),ConfirmRecordAction,CancelRecordAction,ShowArchivedDentists,
    EditOrderMetadata(i64),SaveOrderMetadata,CancelOrderMetadata,DuplicateOrder(i64),
    Received(String),PatientRef(String),AgreedPrice(String),ExportWorkOrder(i64),
    QueuePrescription,RemoveQueuedPrescription(usize),EditQueuedPrescription(usize),
    ToggleRxUnits,
    WorkflowKind(String),WorkflowToggle(String),WorkflowMove(usize,bool),WorkflowReset,SaveWorkflow,
    ToothRole(u8,String),ToothShade(u8,String),ToothNotes(u8,String),
    OpenPrescription(bool),EditPrescription(i64),ClosePrescription,ToggleRxAdvanced,ReviewPrescription,BackPrescription,SavePrescription,CustomKind,CustomMaterial,
    ReferenceCategory(String),ReferenceLabel(String),EditReference(i64),CancelReference,SaveReference,ReferenceActive(i64,bool),
    BarcodeInput(String),ScanOrder,ExportLabel(i64),
    ToggleCalendar(crate::calendar::Target),ShiftCalendar(i32),CalendarDay(u32),CalendarToday,
    ShadeSystem(String),MaterialBrand(String),Manufacturer(String),Translucency(String),ManufacturingMethod(String),PrescriptionInstructions(String),
    FirstName(String),Practice(String),DentistEmail(String),DentistPhone(String),EditDentist(i64),CancelDentistEdit,AppearanceMode(String),Accent(String),
    GenerateReference,
    PickCaseFiles, DroppedCaseFile(std::path::PathBuf), CaseJobFinished(u64,i64,crate::case_files::Folder,Result<(usize,Vec<String>),String>),
    OpenCaseFolder(i64,crate::case_files::Folder),
    BrowseCase(i64,crate::case_files::Folder), CaseSource(String), ImportCaseFile, RevealCaseFile(String), CloseCase, RefreshCase,
    ToggleNavigation, ClientQuery(String), CatalogueQuery(String),
    OpenReleases, UpdateFile(String), UpdateHash(String), VerifyUpdate,
    AgendaTitle(String), AgendaDate(String), AgendaTime(String), AddAgenda, CompleteAgenda(i64,bool),
    LoginName(String), Password(String), Confirm(String), Login, Logout, NewName(String), NewPassword(String), NewRole(Role), CreateAccount, AccountActive(i64,bool),
    OldPassword(String), ChangePassword(String), ChangeConfirm(String), SavePassword, DailyBackup(bool),
    ImportDataset(migration::Dataset), ImportFile(String), ImportSource(String), ImportConfirm(String), PreviewImport, ApplyImport,
    BackupNow, BackupSource(String), BackupConfirmation(String), BackupPassword(String), RestoreBackup,
    Navigate(Page), Theme, Name(String), AddDentist, Reference(String), Due(String),
    Notes(String), Dentist(i64), AddOrder, Order(i64), Kind(String), Material(String),
    Teeth(String), Shade(String), Technician(String), AddProsthesis, Advance(i64,String),
    EditTrace(i64), EditBatch(String), EditTech(String), Reason(String), SaveTrace(i64,String), Approve(i64), Rework(i64,String,String),
    StockName(String), StockUnit(String), StockThreshold(String), AddStockItem, SelectStockItem(i64), LotBatch(String), LotExpiry(String), AddStockLot, SelectStockLot(i64), StockQuantity(String), StockReason(String), StockProsthesis(String), MoveStock(bool),
    StaffName(String), StaffSpecialty(String), AddStaff, StaffActive(i64,bool), AssignStaff(i64,i64),
    ExportInvoice(i64),
    InvoiceOrder(i64), InvoiceNumber(String), IssueInvoice, OpenInvoice(i64), PaymentAmount(String), PaymentMethod(String), PaymentReference(String), RecordPayment, MoneyMode(String),
    PriceDentist(i64), PriceItem(i64), CustomPrice(String), SavePrice, RemovePrice(i64,i64), ExpenseCategory(String), ExpenseDescription(String), ExpenseAmount(String), ExpenseDate(String), AddExpense, FinanceMonth(String),
    History(i64), RevisedDue(String), SaveDue, Filter(OrderFilter), Refresh,
    Search(String), CatKind(String), CatMaterial(String), CatPrice(String), AddCatalogue, SelectCatalogue(i64), ToggleTooth(u8), ClearTeeth,
}
