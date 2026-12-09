//! Explicit external discovery. Only validated device identifiers leave the workstation.
use serde_json::Value;
use std::{io::Read,time::{Duration,Instant},sync::{Mutex,OnceLock}};
const ENDPOINT:&str="https://api.fda.gov/device/udi.json";
#[derive(Debug,Clone)]
pub struct Candidate {pub id:String,pub di:String,pub name:String,pub company:String,pub brand:String,pub reference:String,pub model:String,pub description:String,pub retrieved:String}
#[derive(Debug,Clone)]
pub enum Lookup {Found(Vec<Candidate>),NotFound}
pub fn identifier(raw:&str)->Option<String>{
    let s=raw.trim();
    if !matches!(s.len(),8|12|13|14)||!s.bytes().all(|b|b.is_ascii_digit()){return None;}
    let sum:u32=s.bytes().rev().enumerate().map(|(i,b)|u32::from(b-b'0')*if i%2==0{1}else{3}).sum();
    (sum%10==0 && s.bytes().any(|b|b!=b'0')).then(||format!("{:0>14}",s))
}
fn clean(v:&Value,max:usize)->String{
    v.as_str().unwrap_or("").chars().map(|c|if c.is_control(){' '}else{c}).take(max).collect::<String>().trim().to_owned()
}
fn parse(v:&Value,di:&str,retrieved:&str)->Result<Lookup,String>{
    let rows=v["results"].as_array().ok_or("Réponse openFDA invalide.")?;
    if rows.len()>20||v["meta"]["results"]["total"].as_u64().unwrap_or(0)>20{return Err("Trop de résultats : vérifiez le code sur l’emballage.".into());}
    let mut result=Vec::new();
    for row in rows{
        if !row["identifiers"].as_array().is_some_and(|ids|ids.iter().any(|x|x["id"].as_str().and_then(identifier).as_deref()==Some(di))){continue;}
        let id=clean(&row["record_key"],160);
        let brand=clean(&row["brand_name"],160);
        let description=clean(&row["device_description"],500);
        let name=if brand.is_empty(){description.chars().take(160).collect()}else{brand.clone()};
        if id.is_empty()||name.is_empty(){continue;}
        if result.iter().any(|c:&Candidate|c.id==id){continue;}
        result.push(Candidate{id,di:di.into(),name,company:clean(&row["company_name"],160),brand,reference:clean(&row["catalog_number"],160),model:clean(&row["version_or_model_number"],160),description,retrieved:retrieved.into()});
    }
    if result.is_empty(){return Err("Aucun résultat exact exploitable dans la réponse.".into());}
    Ok(Lookup::Found(result))
}
struct CacheEntry{di:String,time:Instant,value:Lookup}
#[derive(Default)]
struct Cache{entries:Vec<CacheEntry>,last_request:Option<Instant>}
static CACHE:OnceLock<Mutex<Cache>>=OnceLock::new();
pub fn lookup(raw:&str)->Result<Lookup,String>{
    let di=identifier(raw).ok_or("Code GTIN non valide ou non pris en charge.")?;
    let cache=CACHE.get_or_init(||Mutex::new(Cache::default()));
    {
        let mut c=cache.lock().map_err(|_|"Cache indisponible.")?;
        c.entries.retain(|e|e.time.elapsed()<match &e.value{Lookup::Found(_)=>Duration::from_secs(86400),Lookup::NotFound=>Duration::from_secs(300)});
        if let Some(e)=c.entries.iter().find(|e|e.di==di){return Ok(e.value.clone());}
        if c.last_request.is_some_and(|t|t.elapsed()<Duration::from_secs(3)){return Err("Recherche trop rapprochée. Réessayez dans quelques secondes.".into());}
        c.last_request=Some(Instant::now());
    }
    let agent=ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(15)).build();
    // Search all equivalent zero-padded GTIN representations, then verify every returned identifier.
    let mut terms=Vec::new();
    for len in [8,12,13,14]{
        let prefix=&di[..14-len];let suffix=&di[14-len..];
        if prefix.bytes().all(|b|b==b'0') && identifier(suffix).as_deref()==Some(di.as_str()){terms.push(format!("identifiers.id:\"{suffix}\""));}
    }
    let query=terms.join(" OR ");
    let response=agent.get(ENDPOINT).set("User-Agent","Novalab-Inventory").set("Accept","application/json").query("search",&query).query("limit","20").call();
    let value=match response{
        Ok(resp)=>{
            if resp.status()!=200{return Err("Réponse inattendue d’openFDA.".into());}
            let mut data=Vec::new();resp.into_reader().take(2*1024*1024+1).read_to_end(&mut data).map_err(|_|"Lecture openFDA interrompue.")?;
            if data.len()>2*1024*1024{return Err("Réponse openFDA trop volumineuse.".into());}
            let v:Value=serde_json::from_slice(&data).map_err(|_|"Réponse openFDA invalide.")?;
            let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_|"Horloge système invalide.")?.as_secs().to_string();
            parse(&v,&di,&now)?
        },
        Err(ureq::Error::Status(404,resp))=>{
            let mut body=String::new();resp.into_reader().take(8192).read_to_string(&mut body).map_err(|_|"Réponse openFDA illisible.")?;
            let v:Value=serde_json::from_str(&body).map_err(|_|"Réponse openFDA invalide.")?;
            if v["error"]["code"].as_str()!=Some("NOT_FOUND"){return Err("Service openFDA indisponible.".into());}
            Lookup::NotFound
        },
        Err(ureq::Error::Status(429,_))|Err(ureq::Error::Status(403,_))=>return Err("Quota openFDA atteint ou accès limité. Saisie manuelle disponible.".into()),
        Err(ureq::Error::Status(n,_))=>return Err(format!("Service openFDA indisponible (HTTP {n}).")),
        Err(_)=>return Err("Connexion openFDA impossible ou délai dépassé. Saisie manuelle disponible.".into()),
    };
    if let Ok(mut c)=cache.lock(){if c.entries.len()>=64{c.entries.remove(0);}c.entries.push(CacheEntry{di,time:Instant::now(),value:value.clone()});}
    Ok(value)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn exact_identifier_only(){
        assert_eq!(identifier("4006381333931").as_deref(),Some("04006381333931"));
        assert!(identifier("4006381333932").is_none());
        assert!(identifier("(01)04006381333931(10)LOT").is_none());
        let v=serde_json::json!({"results":[{"record_key":"R1","brand_name":"Example","identifiers":[{"id":"4006381333931"}]},{"record_key":"R2","brand_name":"Wrong","identifiers":[{"id":"00000000000000"}]}]});
        match parse(&v,"04006381333931","123").unwrap(){Lookup::Found(v)=>assert_eq!(v.len(),1),_=>panic!()}
    }
}
