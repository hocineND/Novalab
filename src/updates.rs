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
