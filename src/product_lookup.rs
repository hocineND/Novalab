//! Explicit external discovery. Only validated device identifiers leave the workstation.
use serde_json::Value;
use std::{io::Read,time::{Duration,Instant},sync::{Mutex,OnceLock}};
const ENDPOINT:&str="https://api.fda.gov/device/udi.json";
const GUDID:&str="https://accessgudid.nlm.nih.gov/api/v2/devices/lookup.json";
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Provider{OpenFda,AccessGudid}
impl Provider{pub fn label(self)->&'static str{match self{Self::OpenFda=>"openFDA",Self::AccessGudid=>"AccessGUDID"}} pub fn url(self)->&'static str{match self{Self::OpenFda=>ENDPOINT,Self::AccessGudid=>GUDID}}}
#[derive(Debug,Clone)]
pub struct Candidate {pub provider:Provider,pub id:String,pub di:String,pub name:String,pub company:String,pub brand:String,pub reference:String,pub model:String,pub description:String,pub retrieved:String}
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
        result.push(Candidate{provider:Provider::OpenFda,id,di:di.into(),name,company:clean(&row["company_name"],160),brand,reference:clean(&row["catalog_number"],160),model:clean(&row["version_or_model_number"],160),description,retrieved:retrieved.into()});
    }
    if result.is_empty(){return Err("Aucun résultat exact exploitable dans la réponse.".into());}
    Ok(Lookup::Found(result))
}
struct CacheEntry{di:String,time:Instant,value:Lookup}
#[derive(Default)]
struct Cache{entries:Vec<CacheEntry>,last_request:Option<Instant>}
static CACHE:OnceLock<Mutex<Cache>>=OnceLock::new();
pub fn lookup(raw:&str,cache_path:&std::path::Path)->Result<Lookup,String>{
    let di=identifier(raw).ok_or("Code GTIN non valide ou non pris en charge.")?;
    if let Some(value)=persistent_read(cache_path,&di){return Ok(value);}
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
    let value=match value{Lookup::NotFound=>match gudid_lookup(&di)?{Some(c)=>Lookup::Found(vec![c]),None=>Lookup::NotFound},other=>other};
    // Persist only unrestricted openFDA identity fields. AccessGUDID is session-only pending reuse review.
    if matches!(&value,Lookup::Found(v) if v.iter().all(|c|c.provider==Provider::OpenFda)){persistent_write(cache_path,&di,&value);}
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

fn parse_gudid(v:&Value,di:&str,retrieved:&str)->Result<Candidate,String>{
    let d=&v["gudid"]["device"];
    let identifiers=&d["identifiers"]["identifier"];
    let matches=|x:&Value|x["deviceIdIssuingAgency"].as_str()==Some("GS1")&&x["deviceId"].as_str().and_then(identifier).as_deref()==Some(di);
    if !identifiers.as_array().map_or_else(||matches(identifiers),|a|a.iter().any(matches)){return Err("AccessGUDID : identifiant différent.".into());}
    if d["deviceRecordStatus"].as_str()!=Some("Published"){return Err("AccessGUDID : fiche non publiée.".into());}
    let id=clean(&d["publicDeviceRecordKey"],160);let brand=clean(&d["brandName"],160);let description=clean(&d["deviceDescription"],500);
    let name=if brand.is_empty(){description.chars().take(160).collect()}else{brand.clone()};
    if id.is_empty()||name.is_empty(){return Err("AccessGUDID : fiche incomplète.".into());}
    // Do not extract DUNS, GMDN terms, contacts, clinical or regulatory claims.
    Ok(Candidate{provider:Provider::AccessGudid,id,di:di.into(),name,company:clean(&d["companyName"],160),brand,reference:clean(&d["catalogNumber"],160),model:clean(&d["versionModelNumber"],160),description,retrieved:retrieved.into()})
}
fn gudid_lookup(di:&str)->Result<Option<Candidate>,String>{
    let agent=ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(15)).build();
    let response=agent.get(GUDID).set("User-Agent","Novalab-Inventory").set("Accept","application/json").query("di",di).call();
    match response{
        Ok(resp) if resp.status()==200=>{
            let mut data=Vec::new();resp.into_reader().take(2*1024*1024+1).read_to_end(&mut data).map_err(|_|"Lecture AccessGUDID interrompue.")?;
            if data.len()>2*1024*1024{return Err("Réponse AccessGUDID trop volumineuse.".into());}
            let v:Value=serde_json::from_slice(&data).map_err(|_|"Réponse AccessGUDID invalide.")?;
            Ok(Some(parse_gudid(&v,di,&now().ok_or("Horloge système invalide.")?.to_string())?))
        },
        Err(ureq::Error::Status(404,_))=>Ok(None),
        Err(ureq::Error::Status(n,_))=>Err(format!("AccessGUDID indisponible (HTTP {n}). Saisie manuelle disponible.")),
        _=>Err("Connexion AccessGUDID impossible. Saisie manuelle disponible.".into())
    }
}
fn now()->Option<u64>{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d|d.as_secs())}
// Independent disposable SQLite file; never included in the laboratory backup.
fn cache_db(path:&std::path::Path)->Option<rusqlite::Connection>{
    let c=rusqlite::Connection::open(path).ok()?;
    c.busy_timeout(Duration::from_secs(2)).ok()?;
    c.execute_batch("CREATE TABLE IF NOT EXISTS lookup_cache(di TEXT PRIMARY KEY, fetched INTEGER NOT NULL, payload TEXT NOT NULL CHECK(length(payload)<=65536));").ok()?;
    Some(c)
}
fn persistent_read(path:&std::path::Path,di:&str)->Option<Lookup>{
    let c=cache_db(path)?;let time=i64::try_from(now()?).ok()?;
    let (fetched,payload):(i64,String)=c.query_row("SELECT fetched,payload FROM lookup_cache WHERE di=?1 AND fetched<=?2 AND fetched>?2-86400",[rusqlite::types::Value::Text(di.into()),rusqlite::types::Value::Integer(time)],|r|Ok((r.get(0)?,r.get(1)?))).ok()?;
    if payload.len()>65536{return None;}
    let v:Value=serde_json::from_str(&payload).ok()?;
    parse(&v,di,&fetched.to_string()).ok()
}
fn persistent_write(path:&std::path::Path,di:&str,value:&Lookup){
    let Lookup::Found(rows)=value else{return;};if rows.is_empty()||rows.iter().any(|r|r.provider!=Provider::OpenFda){return;}
    let Some(c)=cache_db(path) else{return;};let Some(time)=now().and_then(|n|i64::try_from(n).ok()) else{return;};
    let payload=serde_json::json!({"results":rows.iter().map(|r|serde_json::json!({"record_key":r.id,"brand_name":r.brand,"device_description":r.description,"company_name":r.company,"catalog_number":r.reference,"version_or_model_number":r.model,"identifiers":[{"id":r.di}]})).collect::<Vec<_>>()}).to_string();
    if payload.len()>65536{return;}
    let _=c.execute("INSERT INTO lookup_cache(di,fetched,payload) VALUES(?1,?2,?3) ON CONFLICT(di) DO UPDATE SET fetched=excluded.fetched,payload=excluded.payload",rusqlite::params![di,time,payload]);
    let _=c.execute("DELETE FROM lookup_cache WHERE fetched<=?1-86400 OR fetched>?1",[time]);
    let _=c.execute("DELETE FROM lookup_cache WHERE di IN (SELECT di FROM lookup_cache ORDER BY fetched DESC,di LIMIT -1 OFFSET 512)",[]);
}
#[cfg(test)]mod fallback_tests{
    use super::*;
    #[test]fn exact_gudid_and_restricted_fields(){
        let v=serde_json::json!({"gudid":{"device":{"publicDeviceRecordKey":"test","deviceRecordStatus":"Published","brandName":"Example","companyName":"Labeler","dunsNumber":"ignored","identifiers":{"identifier":[{"deviceId":"04006381333931","deviceIdIssuingAgency":"GS1"}]}}}});
        assert_eq!(parse_gudid(&v,"04006381333931","123").unwrap().provider,Provider::AccessGudid);
        assert!(parse_gudid(&v,"00000000000001","123").is_err());
    }
    #[test]fn persistent_roundtrip(){
        let path=std::env::temp_dir().join(format!("novalab-lookup-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let di="04006381333931";
        let v=serde_json::json!({"results":[{"record_key":"R","brand_name":"Example","identifiers":[{"id":di}]}]});
        let value=parse(&v,di,"123").unwrap();persistent_write(&path,di,&value);
        assert!(matches!(persistent_read(&path,di),Some(Lookup::Found(_))));
        std::fs::remove_file(path).unwrap();
    }
}
