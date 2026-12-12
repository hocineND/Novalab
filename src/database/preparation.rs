//! Append-only preparation records. No fiscal posting, payroll approval or payment.
use crate::auth::Account;
use rusqlite::{params, TransactionBehavior};
use std::path::Path;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Preparation { Contract, Month, Issuer, Customer, Rule }
impl Preparation {
    pub fn personnel(self)->bool{matches!(self,Self::Contract|Self::Month)}
    pub fn label(self)->&'static str{match self{
        Self::Contract=>"Contrat",Self::Month=>"Variables de paie",Self::Issuer=>"Laboratoire",
        Self::Customer=>"Client",Self::Rule=>"Règle à vérifier",
    }}
    fn key(self)->&'static str{match self{
        Self::Contract=>"contract",Self::Month=>"month",Self::Issuer=>"issuer",Self::Customer=>"customer",Self::Rule=>"rule",
    }}
    // Stable storage keys are independent of translated captions.
    pub fn fields(self)->&'static [(&'static str,&'static str)]{match self{
        Self::Contract=>&[("reference","Référence du contrat"),("type","Type de contrat"),("end","Fin éventuelle (AAAA-MM-JJ)"),("base","Base mensuelle (DA)"),("minutes","Minutes contractuelles / mois"),("classification","Classification"),("affiliation","Affiliation sociale à vérifier")],
        Self::Month=>&[("reference","Référence du relevé"),("worked","Minutes travaillées hors heures supplémentaires"),("overtime","Minutes supplémentaires"),("absence","Absences (min)"),("leave","Congés (min)"),("bonus","Prime exceptionnelle (DA)"),("benefit","Avantage en nature (DA)"),("refund","Frais remboursés (DA)"),("deduction","Autres retenues (DA)"),("reason","Observation / justification")],
        Self::Issuer|Self::Customer=>&[("name","Nom ou raison sociale"),("address","Adresse"),("contact","Contact"),("activity","Activité"),("form","Forme juridique"),("nif","NIF"),("nis","NIS"),("rc","RC si applicable"),("registration","Inscription professionnelle"),("capital","Capital si applicable (DA)"),("regime","Régime déclaré à vérifier"),("evidence","Pièce de référence")],
        Self::Rule=>&[("reference","Référence et version"),("category","Catégorie fiscale ou sociale"),("source","Source officielle"),("article","Article"),("end","Fin éventuelle (AAAA-MM-JJ)"),("scope","Champ d’application"),("terms","Taux, bases et arrondis à vérifier"),("exemption","Exonération et mention éventuelle")],
    }}
}

#[derive(Default)]
pub struct PreparationForm {
    pub rule_key:String,pub kind:Option<Preparation>,pub subject:i64,pub period:String,pub revision:Option<i64>,
    pub values:std::collections::BTreeMap<String,String>,pub dirty:bool,pub loaded:bool,
    pub history:Vec<String>,
}
impl PreparationForm{
    fn validate_key(&self)->Result<Preparation,String>{
        let kind=self.kind.ok_or("Choisissez une fiche.")?;
        let dated=if kind==Preparation::Month{crate::month_valid(&self.period)}else{crate::date_valid(&self.period)};
        if self.period.is_empty()||!dated{return Err("Vérifiez la période ou la date d’effet.".into());}
        if kind.personnel()||kind==Preparation::Customer{
            if self.subject<=0{return Err("Choisissez la personne concernée.".into());}
        }else if self.subject!=0{return Err("Fiche incorrecte.".into());}
        if kind==Preparation::Rule&&(self.rule_key.trim().is_empty()||self.rule_key.chars().count()>100||self.rule_key.chars().any(char::is_control)){return Err("Indiquez le code de la règle.".into());}
        Ok(kind)
    }
    fn validate_values(&self,kind:Preparation)->Result<(),String>{
        for &(key,label) in kind.fields(){
            let v=self.values.get(key).map(|s|s.trim()).unwrap_or("");
            if v.is_empty(){
                if matches!(key,"reference"|"name"|"base"|"minutes"|"worked"|"category"|"source"|"article"){
                    return Err(format!("À renseigner : {label}"));
                }
                continue;
            }
            let valid=match key{
                "end"=>crate::date_valid(v)&&v>=self.period.as_str(),
                "minutes"=>v.parse::<u32>().is_ok_and(|n|(1..=44640).contains(&n)),
                "worked"|"overtime"|"absence"|"leave"=>v.parse::<u32>().is_ok_and(|n|n<=44640),
                "base"|"bonus"|"benefit"|"refund"|"deduction"|"capital"=>super::parse_price(v).is_some_and(|n|n>=0&&(key!="base"||n>0)),
                _=>true,
            };
            if !valid||v.chars().count()>500||v.chars().any(char::is_control){return Err(format!("Valeur incorrecte : {label}"));}
        }
        Ok(())
    }
}

pub fn prepare_record(path:&Path,actor:&Account,form:&mut PreparationForm,save:bool)->Result<(),String>{
    let kind=form.validate_key()?;
    if save{
        if !form.loaded||!form.dirty{return Err("Ouvrez la fiche avant de la modifier.".into());}
        form.validate_values(kind)?;
    }else if form.dirty{return Err("Enregistrez ou annulez les modifications.".into());}
    let err=|e:rusqlite::Error|e.to_string();
    let mut c=super::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(if save{TransactionBehavior::Immediate}else{TransactionBehavior::Deferred}).map_err(err)?;
    if !super::finance::finance_admin(&tx,actor).map_err(err)?{return Err("Accès refusé.".into());}
    let lookup=match kind{
        Preparation::Contract|Preparation::Month=>Some("SELECT id FROM personnel WHERE id=?1"),
        Preparation::Customer=>Some("SELECT id FROM dentists WHERE id=?1"),
        _=>None,
    };
    if let Some(sql)=lookup{tx.query_row(sql,[form.subject],|r|r.get::<_,i64>(0)).map_err(err)?;}
    let rule=if kind==Preparation::Rule{form.rule_key.trim()}else{""};
    let current:Option<i64>=tx.query_row("SELECT max(id) FROM preparation_records WHERE kind=?1 AND subject=?2 AND period=?3 AND rule_key=?4",
        params![kind.key(),form.subject,form.period,rule],|r|r.get(0)).map_err(err)?;
    if save{
        if current!=form.revision{return Err("Cette fiche a changé. Conservez vos notes puis rouvrez-la.".into());}
        let data=serde_json::to_string(&form.values).map_err(|e|e.to_string())?;
        tx.execute("INSERT INTO preparation_records(kind,subject,period,rule_key,previous_id,actor_id,content) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![kind.key(),form.subject,form.period,rule,current,actor.id,data]).map_err(err)?;
    }
    let mut history=Vec::new();
    let mut values=Default::default();
    let mut revision=None;
    {
        let mut q=tx.prepare("SELECT p.id,p.created_at,a.username,p.content FROM preparation_records p JOIN accounts a ON a.id=p.actor_id WHERE p.kind=?1 AND p.subject=?2 AND p.period=?3 AND rule_key=?4 ORDER BY p.id DESC LIMIT 20").map_err(err)?;
        let mut rows=q.query(params![kind.key(),form.subject,form.period,rule]).map_err(err)?;
        while let Some(row)=rows.next().map_err(err)?{
            let id:i64=row.get(0).map_err(err)?;
            if revision.is_none(){
                values=serde_json::from_str(&row.get::<_,String>(3).map_err(err)?).map_err(|e|e.to_string())?;
                revision=Some(id);
            }
            history.push(format!("#{id} · {} UTC · {}",row.get::<_,String>(1).map_err(err)?,row.get::<_,String>(2).map_err(err)?));
        }
    }
    tx.commit().map_err(err)?;
    form.history=history;form.values=values;form.revision=revision;form.loaded=true;form.dirty=false;
    Ok(())
}
