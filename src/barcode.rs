//! Code 128-B order identifiers and vector PDF labels. No patient data.
use std::{path::{Path,PathBuf},io::Write};
use std::fmt::Write as _;
const PATTERNS:[&str;107]=[
"212222","222122","222221","121223","121322","131222","122213","122312","132212","221213","221312","231212","112232","122132","122231","113222","123122","123221","223211","221132","221231","213212","223112","312131","311222","321122","321221","312212","322112","322211","212123","212321","232121","111323","131123","131321","112313","132113","132311","211313","231113","231311","112133","112331","132131","113123","113321","133121","313121","211331","231131","213113","213311","213131","311123","311321","331121","312113","312311","332111","314111","221411","431111","111224","111422","121124","121421","141122","141221","112214","112412","122114","122411","142112","142211","241211","221114","413111","241112","134111","111242","121142","121241","114212","124112","124211","411212","421112","421211","212141","214121","412121","111143","111341","131141","114113","114311","411113","411311","113141","114131","311141","411131","211412","211214","211232","2331112"];
pub fn symbols(s:&str)->Result<Vec<usize>,String>{
    if s.is_empty()||s.len()>40||!s.bytes().all(|b|(32..=126).contains(&b)){return Err("Référence non compatible Code 128 (1 à 40 caractères ASCII).".into());}
    let mut result=vec![104];let mut sum=104;
    for (i,b) in s.bytes().enumerate(){let n=(b-32) as usize;result.push(n);sum+=(i+1)*n;}
    result.push(sum%103);result.push(106);Ok(result)
}
fn stream(reference:&str)->Result<String,String>{
    let symbols=symbols(reference)?;
    let modules:usize=symbols.iter().map(|&i|PATTERNS[i].bytes().map(|b|(b-b'0') as usize).sum::<usize>()).sum();
    let width=226.77;let height=99.21;let module=((width-12.0)/(modules+20) as f64).min(1.42);
    if module<0.70866{return Err("Référence trop longue pour une étiquette 80 × 35 mm.".into());}
    let x0=36.0;let y0=700.0;let mut s=String::new();
    writeln!(s,"0 G 0.3 w {x0} {y0} {width} {height} re S").unwrap();
    let mut x=x0+(width-(modules+20) as f64*module)/2.0+10.0*module;
    s.push_str("0 g\n");
    for i in symbols{for (j,b) in PATTERNS[i].bytes().enumerate(){let w=(b-b'0') as f64*module;if j%2==0{writeln!(s,"{x:.4} {:.4} {w:.4} 41 re f",y0+27.0).unwrap();}x+=w;}}
    let literal=reference.bytes().map(|b|format!("\\{b:03o}")).collect::<String>();
    writeln!(s,"BT /F1 11 Tf 1 0 0 1 {} {} Tm (NOVALAB) Tj ET",x0+8.0,y0+82.0).unwrap();
    writeln!(s,"BT /F1 8 Tf 1 0 0 1 {} {} Tm ({literal}) Tj ET",x0+8.0,y0+12.0).unwrap();Ok(s)
}
pub fn pdf(reference:&str)->Result<Vec<u8>,String>{
    let content=stream(reference)?;
    let objects=vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595.28 841.89] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        format!("<< /Length {} >>\nstream\n{}endstream",content.len(),content)
    ];
    let mut out=b"%PDF-1.4\n".to_vec();let mut offsets=vec![];
    for (i,obj) in objects.iter().enumerate(){offsets.push(out.len());writeln!(&mut out,"{} 0 obj\n{}\nendobj",i+1,obj).unwrap();}
    let start=out.len();write!(&mut out,"xref\n0 6\n0000000000 65535 f \n").unwrap();
    for offset in offsets{writeln!(&mut out,"{offset:010} 00000 n ").unwrap();}
    write!(&mut out,"trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n").unwrap();Ok(out)
}
pub fn export(db:&Path,id:i64,reference:&str)->Result<PathBuf,String>{
    let bytes=pdf(reference)?;
    let dir=crate::case_files::ensure(db,id,reference)?.join("07_Livraison");
    for n in 0..10000{let p=dir.join(format!("Etiquette-{id}-{n}.pdf"));match std::fs::OpenOptions::new().write(true).create_new(true).open(&p){
        Ok(mut f)=>{if let Err(e)=f.write_all(&bytes).and_then(|_|f.sync_all()){drop(f);let _=std::fs::remove_file(&p);return Err(e.to_string());}return Ok(p);},
        Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e.to_string())
    }}
    Err("Trop de copies d’étiquette.".into())
}
#[cfg(test)]mod tests{use super::*;#[test]fn known_code128(){assert_eq!(symbols("AB").unwrap(),vec![104,33,34,102,106]);assert!(symbols("é").is_err());for (i,p) in PATTERNS.iter().enumerate(){assert_eq!(p.bytes().map(|b|(b-b'0') as usize).sum::<usize>(),if i==106{13}else{11});}assert!(pdf("NOV-2026-000001").unwrap().starts_with(b"%PDF-1.4"));}}
