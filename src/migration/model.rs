#[derive(Debug,Default)]
pub struct Report {pub new:usize,pub unchanged:usize,pub conflicts:usize}
impl Report {
    pub fn summary(&self)->String{format!("Nouveaux : {} | Déjà importés : {} | Conflits : {}",self.new,self.unchanged,self.conflicts)}
}

#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
pub enum Dataset {#[default] Clients, Products, Orders, Invoices, Payments, Expenses, Stock, Prostheses, Agenda}
impl Dataset{
    pub fn label(self)->&'static str{match self{Self::Clients=>"Clients",Self::Products=>"Catalogue",Self::Orders=>"Commandes",Self::Invoices=>"Factures historiques",Self::Payments=>"Règlements historiques",Self::Expenses=>"Dépenses historiques",Self::Stock=>"Stock historique",Self::Prostheses=>"Détails prothèses",Self::Agenda=>"Agenda"}}
    pub fn header(self)->&'static str{match self{Self::Clients=>"legacy_id;name",Self::Products=>"legacy_id;kind;material;price_dzd",Self::Orders=>"legacy_id;client_id;product_id;received_on;due_on;quantity;stage",Self::Invoices=>"legacy_id;order_id;number;issued_on;total_dzd;balance_dzd",Self::Payments=>"legacy_id;invoice_id;paid_on;amount_dzd;method;reference",Self::Expenses=>"legacy_id;category;description;spent_on;amount_dzd",Self::Stock=>"legacy_id;name;unit;threshold;batch;expiry;quantity",Self::Prostheses=>"legacy_id;order_id;unit_index;teeth;shade;technician;batch",Self::Agenda=>"legacy_id;title;date;time;done"}}
}
