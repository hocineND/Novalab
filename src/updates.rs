use sha2::{Digest,Sha256};
use std::io::Read;
use std::path::Path;
pub const RELEASES:&str="https://github.com/hocineND/Novalab/releases";
pub fn open_releases()->Result<(),String>{
    #[cfg(target_os="windows")]
    {std::process::Command::new("explorer.exe").arg(RELEASES).spawn().map(|_|()).map_err(|e|e.to_string())}
    #[cfg(not(target_os="windows"))]
    {Err("Windows requis".into())}
}
pub fn verify(path:&Path,expected:&str)->Result<(),String>{
    let expected=expected.trim();
    if expected.len()!=64||!expected.bytes().all(|b|b.is_ascii_hexdigit()){return Err("SHA-256 : 64 caractères hexadécimaux requis".into());}
    let mut file=std::fs::File::open(path).map_err(|e|e.to_string())?;
    if !file.metadata().map_err(|e|e.to_string())?.is_file(){return Err("Fichier requis".into());}
    let mut sha=Sha256::new();
    let mut buf=[0u8;65536];
    loop{let n=file.read(&mut buf).map_err(|e|e.to_string())?;if n==0{break;}sha.update(&buf[..n]);}
    if !format!("{:x}",sha.finalize()).eq_ignore_ascii_case(expected){return Err("SHA-256 différent : ne pas installer ce fichier".into());}
    Ok(())
}
#[cfg(test)]
mod tests{
    #[test]fn checksum(){
        let p=std::env::temp_dir().join(format!("novalab-sha-{}",std::process::id()));
        std::fs::write(&p,b"abc").unwrap();
        assert!(super::verify(&p,"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").is_ok());
        assert!(super::verify(&p,&"0".repeat(64)).is_err());
        std::fs::remove_file(p).unwrap();
    }
}

pub const BUILD:&str=env!("NOVALAB_BUILD");

// Local installation preference, deliberately outside the database and installer directory.
fn channel_file(db:Option<&Path>)->Option<std::path::PathBuf>{Some(db?.parent()?.parent()?.join("update-channel.txt"))}
fn parse_channel(raw:&str,default:bool)->bool{match raw.trim(){"development"=>true,"stable"=>false,_=>default}}
pub fn development_channel(db:Option<&Path>)->bool{
    let default=env!("NOVALAB_CHANNEL")=="development";
    channel_file(db).and_then(|p|std::fs::read_to_string(p).ok()).map_or(default,|raw|parse_channel(&raw,default))
}
pub fn save_channel(db:Option<&Path>,dev:bool)->Result<(),String>{
    let p=channel_file(db).ok_or("Dossier de préférences indisponible.")?;
    std::fs::write(p,if dev{"development\n"}else{"stable\n"}).map_err(|e|format!("Enregistrement du canal impossible : {e}"))
}
#[cfg(test)]mod channel_tests{
    use super::*;
    #[test]fn explicit_preference_overrides_build_default(){
        assert!(!parse_channel("stable\n",true));
        assert!(parse_channel("development\n",false));
        assert!(parse_channel("",true));
        assert!(!parse_channel("invalid",false));
    }
    #[test]fn preference_survives_reload(){
        let root=std::env::temp_dir().join(format!("novalab-channel-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("data")).unwrap();
        let db=root.join("data").join("novalab.db");
        save_channel(Some(&db),true).unwrap();assert!(development_channel(Some(&db)));
        save_channel(Some(&db),false).unwrap();assert!(!development_channel(Some(&db)));
        std::fs::remove_dir_all(root).unwrap();
    }
}
const API:&str="https://api.github.com/repos/hocineND/Novalab";
#[derive(Debug,Clone)]
pub struct Available{pub build:u64,pub tag:String,pub name:String,pub installer:u64,pub checksums:u64,pub size:u64}
#[cfg(windows)]
fn credential()->Result<keyring::Entry,String>{keyring::Entry::new("Novalab GitHub Updates","hocineND/Novalab").map_err(|_|"Gestionnaire d’identifiants indisponible".into())}
pub fn store_token(token:&str)->Result<(),String>{
    let token=token.trim();if token.is_empty()||token.len()>512||!token.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'){return Err("Jeton GitHub invalide.".into());}
    #[cfg(windows)]{credential()?.set_password(token).map_err(|_|"Enregistrement sécurisé impossible.".into())}
    #[cfg(not(windows))]{Err("Windows requis".into())}
}
pub fn forget_token()->Result<(),String>{
    #[cfg(windows)]{match credential()?.delete_credential(){Ok(())|Err(keyring::Error::NoEntry)=>Ok(()),Err(_)=>Err("Suppression du jeton impossible.".into())}}
    #[cfg(not(windows))]{Err("Windows requis".into())}
}
// Public releases require no credentials. Keep stored tokens available for
// authenticated API rate limits, without making Credential Manager mandatory.
fn token()->Option<String>{
    #[cfg(windows)]{credential().ok().and_then(|e|e.get_password().ok()).filter(|s|!s.trim().is_empty())}
    #[cfg(not(windows))]{None}
}
fn agent()->ureq::Agent{ureq::AgentBuilder::new().redirects(0).timeout_connect(std::time::Duration::from_secs(15)).timeout_read(std::time::Duration::from_secs(60)).build()}
fn request(url:&str,secret:Option<&str>,accept:&str)->ureq::Request{
    let request=agent().get(url).set("User-Agent","Novalab-Updater").set("Accept",accept).set("X-GitHub-Api-Version","2022-11-28");
    if let Some(secret)=secret{request.set("Authorization",&format!("Bearer {secret}"))}else{request}
}
fn http_error(e:ureq::Error)->String{match e{ureq::Error::Status(403,_)|ureq::Error::Status(429,_)=>"GitHub : accès limité ou quota API atteint. Réessayez plus tard ; un jeton reste facultatif.".into(),ureq::Error::Status(n,_)=>format!("GitHub : HTTP {n}."),_=>"Connexion HTTPS impossible.".into()}}
fn api_response(url:&str,secret:Option<&str>,accept:&str)->Result<ureq::Response,String>{
    match request(url,secret,accept).call(){
        Err(ureq::Error::Status(401|403,_)) if secret.is_some()=>request(url,None,accept).call().map_err(http_error),
        other=>other.map_err(http_error)
    }
}
fn parse_build(tag:&str)->Option<u64>{tag.strip_prefix("dev-build-")?.parse().ok()}
fn choose(releases:&serde_json::Value,current:u64,development:bool)->Option<Available>{
    let mut best:Option<Available>=None;
    for release in releases.as_array()?{
        if release["draft"].as_bool()!=Some(false){continue;}
        let tag=release["tag_name"].as_str().unwrap_or("");
        // Development opt-in includes stable releases; stable excludes prereleases.
        // Both channels retain monotonic workflow build numbers and reject drafts.
        let build=match release["prerelease"].as_bool(){
            Some(true) if development=>parse_build(tag),
            Some(false)=>tag.rsplit_once("-build-").and_then(|(version,n)|{
                let parts:Vec<_>=version.strip_prefix('v')?.split('.').collect();
                if parts.len()!=3||!parts.iter().all(|p|!p.is_empty()&&p.bytes().all(|b|b.is_ascii_digit())){return None;}
                n.parse::<u64>().ok()
            }),
            _=>None,
        };
        let Some(build)=build else{continue;};
        if build<=current||best.as_ref().is_some_and(|b|b.build>=build){continue;}
        let Some(assets)=release["assets"].as_array() else{continue;};
        let setup=assets.iter().find(|a|a["name"].as_str().is_some_and(|n|n.starts_with("Novalab-Setup-")&&n.ends_with("-x64.exe")&&n.bytes().all(|b|b.is_ascii_alphanumeric()||b".-_".contains(&b))));
        let checksums=assets.iter().find(|a|a["name"].as_str()==Some("SHA256SUMS.txt"));
        if let (Some(s),Some(c))=(setup,checksums){
            if let (Some(installer),Some(checksums),Some(name),Some(size))=(s["id"].as_u64(),c["id"].as_u64(),s["name"].as_str(),s["size"].as_u64()){
                // Versioned stable tags must agree with the installer filename.
                if let Some((version,_))=tag.rsplit_once("-build-"){
                    if version.starts_with('v') && name!=format!("Novalab-Setup-{}-x64.exe",&version[1..]){continue;}
                }
                // New stamped installers use the workflow number as patch.
                // Legacy releases remain eligible by their existing build tags.
                if size>0&&size<=300*1024*1024{best=Some(Available{build,tag:tag.into(),name:name.into(),installer,checksums,size});}
            }
        }
    }
    best
}
pub fn check(development:bool)->Result<Option<Available>,String>{
    let secret=token();let mut best=None;let current=BUILD.parse().unwrap_or(0);
    for page in 1..=5{
        let url=format!("{API}/releases?per_page=100&page={page}");
        let resp=api_response(&url,secret.as_deref(),"application/vnd.github+json")?;
        let value:serde_json::Value=serde_json::from_reader(resp.into_reader().take(16*1024*1024)).map_err(|_|"Réponse GitHub invalide.")?;
        if let Some(candidate)=choose(&value,current,development){if best.as_ref().map_or(true,|b:&Available|b.build<candidate.build){best=Some(candidate);}}
        if value.as_array().map_or(true,|a|a.len()<100){break;}
    }
    Ok(best)
}
fn public_asset_url(tag:&str,name:&str)->Result<String,String>{
    let safe=|v:&str|!v.is_empty()&&v.len()<=160&&v!="."&&v!=".."&&v.bytes().all(|b|b.is_ascii_alphanumeric()||b".-_".contains(&b));
    if !safe(tag)||!safe(name){return Err("Nom de publication ou de fichier invalide.".into());}
    Ok(format!("{RELEASES}/download/{tag}/{name}"))
}
fn asset(tag:&str,name:&str)->Result<Box<dyn Read+Send+Sync>,String>{
    // Public browser download endpoint works for published prereleases too.
    // No Authorization header is sent, including on the redirected CDN request.
    let url=public_asset_url(tag,name)?;
    let response=agent().get(&url).set("User-Agent","Novalab-Updater").call().map_err(http_error)?;
    if response.status()==200{return Ok(response.into_reader());}
    if response.status()!=302&&response.status()!=307{return Err("Redirection GitHub inattendue.".into());}
    let location=response.header("Location").ok_or("Adresse de téléchargement manquante.")?;
    // Only GitHub's HTTPS release asset host; never forward the token to it.
    if !location.starts_with("https://release-assets.githubusercontent.com/")&&!location.starts_with("https://objects.githubusercontent.com/"){return Err("Hôte de téléchargement non autorisé.".into());}
    let response=agent().get(location).set("User-Agent","Novalab-Updater").call().map_err(http_error)?;
    if response.status()!=200{return Err("Téléchargement incomplet.".into());}
    Ok(response.into_reader())
}
fn expected_hash(manifest:&str,name:&str)->Result<String,String>{
    let mut matches=manifest.lines().filter_map(|line|{let (hash,file)=line.split_once("  ")?;(file.trim()==name&&hash.len()==64&&hash.bytes().all(|b|b.is_ascii_hexdigit())).then(||hash.to_owned())});
    let hash=matches.next().ok_or("Somme de contrôle absente.")?;
    if matches.next().is_some(){return Err("Sommes de contrôle ambiguës.".into());}Ok(hash)
}
#[derive(Debug,Clone)]
pub struct Downloaded{pub release:Available,pub path:std::path::PathBuf,pub hash:String}
pub fn download(db:&Path,release:Available)->Result<Downloaded,String>{
    let mut manifest=String::new();
    asset(&release.tag,"SHA256SUMS.txt")?.take(65537).read_to_string(&mut manifest).map_err(|_|"Sommes de contrôle illisibles.")?;
    if manifest.len()>65536{return Err("Sommes de contrôle trop volumineuses.".into());}
    let hash=expected_hash(&manifest,&release.name)?;
    let root=db.parent().and_then(Path::parent).ok_or("Dossier Novalab indisponible.")?.join("updates");
    std::fs::create_dir_all(&root).map_err(|e|e.to_string())?;
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
    let dir=root.join(format!("{}-{nonce}",release.build));std::fs::create_dir(&dir).map_err(|e|e.to_string())?;
    let path=dir.join(&release.name);
    let result=(||{let mut file=std::fs::OpenOptions::new().create_new(true).write(true).open(&path).map_err(|e|e.to_string())?;
        let n=std::io::copy(&mut asset(&release.tag,&release.name)?.take(release.size+1),&mut file).map_err(|e|e.to_string())?;
        file.sync_all().map_err(|e|e.to_string())?;drop(file);if n!=release.size{return Err("Taille du téléchargement incorrecte.".into());}verify(&path,&hash)
    })();
    if let Err(e)=result{let _=std::fs::remove_file(&path);return Err(e);}
    Ok(Downloaded{release,path,hash})
}
pub fn prepare_install(db:&Path,download:&Downloaded)->Result<std::path::PathBuf,String>{
    validate_install(db,download)?;
    let saved=crate::backup::create_complete(db)?;
    validate_install(db,download)?;
    Ok(saved)
}
fn validate_install(db:&Path,download:&Downloaded)->Result<(),String>{
    let root=db.parent().and_then(Path::parent).ok_or("Dossier Novalab indisponible.")?.join("updates");
    let path=std::fs::canonicalize(&download.path).map_err(|e|e.to_string())?;
    if !path.starts_with(std::fs::canonicalize(root).map_err(|e|e.to_string())?)||
        download.path.file_name().and_then(|n|n.to_str())!=Some(download.release.name.as_str()){
        return Err("Emplacement de l’installateur invalide.".into());
    }
    let meta=std::fs::symlink_metadata(&download.path).map_err(|e|e.to_string())?;
    if !meta.is_file()||meta.file_type().is_symlink()||meta.len()!=download.release.size{return Err("Installateur modifié.".into());}
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return Err("Point de réanalyse refusé.".into());}}
    if !development_channel(Some(db))&&download.release.tag.starts_with("dev-build-"){return Err("Version expérimentale non autorisée sur le canal stable.".into());}
    if download.release.build<=BUILD.parse().unwrap_or(0){return Err("Version non supérieure.".into());}
    verify(&download.path,&download.hash)
}
pub fn launch_prepared(db:&Path,download:&Downloaded)->Result<(),String>{
    validate_install(db,download)?;
    #[cfg(windows)]{
        // Match the exact registered executable in either Inno Setup scope.
        // Never silently switch scope or use an arbitrary portable directory.
        let current=std::env::current_exe().map_err(|e|e.to_string())?;
        let current=std::fs::canonicalize(current).ok();
        let matches_install=|key:&str|{
            let registered=std::process::Command::new("reg.exe")
                .args(["query",key,"/v","InstallLocation","/reg:64"])
                .output().ok().filter(|o|o.status.success())
                .and_then(|o|{
                    let raw=String::from_utf8_lossy(&o.stdout);
                    raw.lines().find_map(|line|{
                        let (name,value)=line.trim().split_once("REG_SZ")?;
                        (name.trim()=="InstallLocation").then(||std::path::PathBuf::from(value.trim()).join("novalab.exe"))
                    })
                });
            registered.and_then(|p|std::fs::canonicalize(p).ok())
                .zip(current.as_ref())
                .is_some_and(|(a,b)|a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()))
        };
        let user=matches_install(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Novalab.DentalLab.Windows_is1");
        let machine=matches_install(r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\Novalab.DentalLab.Windows_is1");
        let mut command=std::process::Command::new(&download.path);
        command.arg("/NORESTART");
        if user&&!machine{
            let log=download.path.with_extension("install.log");
            command.args(["/CURRENTUSER","/VERYSILENT","/SUPPRESSMSGBOXES","/NOVALABUPDATE=1"])
                .arg(format!("/LOG={}",log.display()));
        }else if machine&&!user{
            // A shared installation is machine-wide; allow the normal wizard
            // and UAC prompt rather than silently elevating a downloaded setup.
            command.arg("/ALLUSERS");
        }
        command.spawn().map_err(|e|e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]{Err("Windows requis".into())}
}
#[cfg(test)]mod updater_tests{use super::*;#[test]fn release_filter(){let v=serde_json::json!([{"draft":false,"prerelease":true,"tag_name":"dev-build-90","assets":[{"id":1,"name":"Novalab-Setup-0.9.1-dev-x64.exe","size":100},{"id":2,"name":"SHA256SUMS.txt"}]}]);assert_eq!(choose(&v,89,true).unwrap().build,90);assert!(choose(&v,90,true).is_none());assert!(choose(&v,0,false).is_none());assert!(expected_hash("bad  file.exe","file.exe").is_err());}}

#[cfg(test)]
mod inclusive_channel_tests{
    use super::*;
    fn release(tag:&str,draft:bool,pre:bool)->serde_json::Value{
        serde_json::json!({"tag_name":tag,"draft":draft,"prerelease":pre,
            "assets":[{"id":1,"name":"Novalab-Setup-1.0.0-x64.exe","size":100},{"id":2,"name":"SHA256SUMS.txt"}]})
    }
    #[test]fn stable_and_development_channels(){
        let stable=release("v1.0.0-build-126",false,false);
        let dev=release("dev-build-117",false,true);
        let draft=release("v1.0.1-build-130",true,false);
        let v=serde_json::json!([stable.clone(),dev,draft]);
        assert_eq!(choose(&v,117,true).unwrap().build,126);
        assert_eq!(choose(&v,117,false).unwrap().build,126);
        assert!(choose(&v,126,true).is_none());
        let newer=serde_json::json!([stable,release("dev-build-127",false,true)]);
        assert_eq!(choose(&newer,117,true).unwrap().build,127);
        assert_eq!(choose(&newer,117,false).unwrap().build,126);
        assert!(choose(&serde_json::json!([release("dev-build-999",false,false)]),0,true).is_none());
    }
}

#[cfg(test)]mod public_download_tests{
    use super::*;
    #[test]fn published_dev_url(){
        assert_eq!(public_asset_url("dev-build-130","SHA256SUMS.txt").unwrap(),"https://github.com/hocineND/Novalab/releases/download/dev-build-130/SHA256SUMS.txt");
        assert!(public_asset_url("../bad","SHA256SUMS.txt").is_err());
        assert!(public_asset_url("dev-build-130","../../bad").is_err());
    }
}

#[cfg(test)]
mod stamped_version_tests {
    use super::*;
    #[test] fn stamped_releases_and_legacy_tags() {
        let releases=serde_json::json!([
            {"draft":false,"prerelease":true,"tag_name":"dev-build-161","assets":[{"id":1,"name":"Novalab-Setup-1.3.161-x64.exe","size":100},{"id":2,"name":"SHA256SUMS.txt"}]},
            {"draft":false,"prerelease":false,"tag_name":"v1.3.160-build-160","assets":[{"id":3,"name":"Novalab-Setup-1.3.160-x64.exe","size":100},{"id":4,"name":"SHA256SUMS.txt"}]},
            {"draft":false,"prerelease":false,"tag_name":"v1.3.162-build-162","assets":[{"id":5,"name":"Novalab-Setup-1.3.159-x64.exe","size":100},{"id":6,"name":"SHA256SUMS.txt"}]}
        ]);
        assert_eq!(choose(&releases,159,true).unwrap().build,161);
        assert_eq!(choose(&releases,159,false).unwrap().build,160);
        assert!(choose(&releases,161,true).is_none());
    }
}
