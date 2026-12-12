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
const LABEL_WIDTH: f64 = 226.77;
const MIN_MODULE: f64 = 0.70866;

fn label_geometry(reference: &str) -> Result<(Vec<usize>,usize,f64),String> {
    let symbols=symbols(reference)?;
    let modules=symbols.iter().map(|&i|PATTERNS[i].bytes().map(|b|usize::from(b-b'0')).sum::<usize>()).sum::<usize>();
    let module=((LABEL_WIDTH-12.0)/(modules+20) as f64).min(1.42);
    if module < MIN_MODULE {return Err("Référence trop longue pour une étiquette 80 × 35 mm.".into());}
    Ok((symbols,modules,module))
}

pub(crate) fn label_reference_valid(reference:&str)->bool {
    label_geometry(reference.trim()).is_ok()
}

fn stream(reference:&str)->Result<String,String>{
    let (symbols,modules,module)=label_geometry(reference)?;
    let width=LABEL_WIDTH;
    let x0=0.0;let y0=0.0;let mut s=String::new();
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
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 226.77 99.21] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".into(),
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

const CARD_W:i32=269;
const CARD_H:i32=207;
fn field(out:&mut String,x:i32,y:&mut i32,label:&str,value:&str,limit:usize,lines:usize,bold:bool)->Result<(),String>{
    let value=value.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars:Vec<char>=format!("{label}{}",if value.is_empty(){"—"}else{&value}).chars().collect();
    let clipped=chars.len()>limit*lines;
    let mut visible:Vec<char>=chars.into_iter().take(limit*lines).collect();
    if clipped{
        let suffix:Vec<char>="... (voir bon)".chars().collect();
        visible.truncate(limit*lines-suffix.len());visible.extend(suffix);
    }
    for part in visible.chunks(limit){
        let s:String=part.iter().collect();
        crate::invoice_pdf::line(out,x,*y,9,bold,&s).map_err(|e|e.to_string())?;
        *y-=11;
    }
    Ok(())
}
fn compact_barcode(out:&mut String,reference:&str,x:i32,y:i32)->Result<(),String>{
    let symbols=match symbols(reference){Ok(s)=>s,Err(_)=>return crate::invoice_pdf::line(out,x+8,y+7,9,false,"Code-barres indisponible").map_err(|e|e.to_string())};
    let modules:usize=symbols.iter().map(|&i|PATTERNS[i].bytes().map(|b|(b-b'0') as usize).sum::<usize>()).sum();
    let module=((CARD_W as f64-16.)/(modules+20) as f64).min(1.42);
    if module<0.70866{return crate::invoice_pdf::line(out,x+8,y+7,9,false,"Code-barres indisponible").map_err(|e|e.to_string());}
    let mut pos=x as f64+(CARD_W as f64-(modules+20) as f64*module)/2.+10.*module;
    for i in symbols{for (j,b) in PATTERNS[i].bytes().enumerate(){let w=(b-b'0') as f64*module;if j%2==0{writeln!(out,"{pos:.4} {y} {w:.4} 21 re f").unwrap();}pos+=w;}}
    Ok(())
}
fn navette_card(out:&mut String,o:&crate::database::Order,p:Option<&crate::database::Prosthesis>,x:i32,y:i32)->Result<(),String>{
    use crate::invoice_pdf::line;
    let emit=|out:&mut String,x,y,size,bold,s:&str|line(out,x,y,size,bold,s).map_err(|e|e.to_string());
    writeln!(out,"0 G 0.6 w {x} {y} {CARD_W} {CARD_H} re S 0 g").unwrap();
    let top=y+CARD_H;
    emit(out,x+8,top-12,9,true,"NOVALAB / FICHE NAVETTE")?;
    // Reference is never silently shortened; size permits a second line.
    let reference:Vec<char>=o.reference.chars().collect();
    if reference.len()>56{return Err("Référence trop longue pour la fiche navette.".into());}
    for (i,part) in reference.chunks(28).enumerate(){emit(out,x+8,top-25-i as i32*11,10,true,&part.iter().collect::<String>())?;}
    let date=|s:&str|if s.is_empty(){"Non définie".into()}else{crate::order_tools::display_date(s)};
    emit(out,x+8,top-49,8,true,"RÉCEPTION")?;
    emit(out,x+139,top-49,8,true,"LIVRAISON PRÉVUE")?;
    emit(out,x+8,top-62,12,true,&date(&o.received))?;
    emit(out,x+139,top-62,12,true,&date(&o.due))?;
    writeln!(out,"0.35 w {} {} m {} {} l S",x+8,top-68,x+CARD_W-8,top-68).unwrap();
    let mut cursor=top-79;
    field(out,x+8,&mut cursor,"Dr : ",&o.dentist,28,1,false)?;
    field(out,x+8,&mut cursor,"Patient : ",&o.patient_ref,28,1,false)?;
    if let Some(p)=p{
        field(out,x+8,&mut cursor,"",&format!("{} / {}",p.kind,p.material),28,2,true)?;
        let config=crate::dental_catalogue::tooth_configuration(&p.teeth);
        let arch=config.map(|c|c.arch()).unwrap_or("Arcade non précisée");
        field(out,x+8,&mut cursor,"",&format!("{arch} | FDI {} | {}",crate::dental_catalogue::format_fdi(&p.teeth),p.shade),28,2,false)?;
        field(out,x+8,&mut cursor,"Rem. : ",&p.details.instructions,28,2,false)?;
    }else{
        field(out,x+8,&mut cursor,"","Prescription à compléter",28,1,true)?;
        field(out,x+8,&mut cursor,"Rem. : ",&o.notes,28,2,false)?;
    }
    if cursor<y+30{return Err("Fiche trop longue.".into());}
    // Reference barcode remains the existing order scanner format; P-ID is printed separately.
    compact_barcode(out,&o.reference,x,y+5)?;
    Ok(())
}
pub fn navette_pdf(o:&crate::database::Order,items:&[crate::database::Prosthesis])->Result<Vec<u8>,String>{
    let mut pages=Vec::new();
    for index in 0..items.len().max(1){
        let mut t=Ticket::new(539);
        t.page_limit=Some(750);
        t.line(&format!("FICHE NAVETTE — {}",o.reference),15,true)?;
        t.dates(&o.received,&o.due,true)?;
        t.line(&format!("Dr : {}",o.dentist),11,false)?;
        t.line(&format!("Patient : {}",o.patient_ref),11,false)?;
        if let Some(p)=items.get(index){
            t.line(&format!("{} / {}",p.kind,p.material),13,true)?;
            t.line(&format!("FDI : {}",crate::dental_catalogue::format_fdi(&p.teeth)),11,true)?;
            t.line(&format!("Teinte : {} {}",p.details.shade_system,p.shade),11,false)?;
            for (label,value) in p.details.technical_fields() {
                if !value.is_empty(){t.line(&format!("{label} : {value}"),11,false)?;}
            }
            if !p.details.instructions.is_empty(){t.line(&format!("Instructions : {}",p.details.instructions),11,false)?;}
            for (n,u) in &p.details.units{t.line(&format!("{n} : {} {} {}",u.role,u.shade,u.notes),11,false)?;}
        }else{t.line("Prescription à compléter",11,true)?;}
        if !o.notes.is_empty(){t.line(&format!("Observations : {}",o.notes),11,false)?;}
        t.finish_page();
        let count=t.pages.len();
        for (i,stream) in t.pages.into_iter().enumerate(){
            let mut page=format!("q 1 0 0 1 28 812 cm\n{stream}Q\n");
            crate::invoice_pdf::line(&mut page,28,30,9,false,&format!("{} — {}/{}",o.reference,i+1,count)).map_err(|e|e.to_string())?;
            compact_barcode(&mut page,&o.reference,300,22)?;
            pages.push(page);
        }
    }
    crate::invoice_pdf::encode_pages(pages).map_err(|e|e.to_string())
}
pub fn export_navette(db:&Path,o:&crate::database::Order,items:&[crate::database::Prosthesis])->Result<PathBuf,String>{
    let bytes=navette_pdf(o,items)?;
    let dir=crate::case_files::ensure(db,o.id,&o.reference)?.join("01_Prescription");
    for n in 0..10000{let p=dir.join(format!("Fiche-navette-{}-{n}.pdf",o.id));match std::fs::OpenOptions::new().write(true).create_new(true).open(&p){
        Ok(mut f)=>{if let Err(e)=f.write_all(&bytes).and_then(|_|f.sync_all()){drop(f);let _=std::fs::remove_file(&p);return Err(e.to_string());}return Ok(p);},
        Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e.to_string())
    }}
    Err("Trop de copies de fiche navette.".into())
}

// Adobe standard Helvetica glyph advance widths (1000 units/em), ASCII 32..126.
// Accented Latin letters use the base letter advance; other WinAnsi symbols
// use their own advances or a conservative upper bound.
const REG:[u16;95]=[
278,278,355,556,556,889,667,191,333,333,389,584,278,333,278,278,
556,556,556,556,556,556,556,556,556,556,278,278,584,584,584,556,1015,
667,667,722,722,667,611,778,722,278,500,667,556,833,722,778,667,778,722,667,611,722,667,944,667,667,611,
278,278,278,469,556,333,
556,556,500,556,556,278,556,556,222,222,500,222,833,556,556,556,556,333,500,278,556,500,722,500,500,500,
334,260,334,584];
const BOLD:[u16;95]=[
278,333,474,556,556,889,722,238,333,333,389,584,278,333,278,278,
556,556,556,556,556,556,556,556,556,556,333,333,584,584,584,611,975,
722,722,722,722,667,611,778,722,278,556,722,611,833,722,778,667,778,722,667,611,722,667,944,667,667,611,
333,278,333,584,556,333,
556,611,556,611,556,333,611,611,278,278,556,278,889,611,611,611,611,389,556,333,611,556,778,556,556,500,
389,280,389,584];
fn glyph_width(c:char,bold:bool)->u16{
    let base=match c{
        'À'|'Á'|'Â'|'Ã'|'Ä'|'Å'=>'A','à'|'á'|'â'|'ã'|'ä'|'å'=>'a',
        'Ç'=>'C','ç'=>'c','È'|'É'|'Ê'|'Ë'=>'E','è'|'é'|'ê'|'ë'=>'e',
        'Ì'|'Í'|'Î'|'Ï'=>'I','ì'|'í'|'î'|'ï'=>'i','Ñ'=>'N','ñ'=>'n',
        'Ò'|'Ó'|'Ô'|'Õ'|'Ö'|'Ø'=>'O','ò'|'ó'|'ô'|'õ'|'ö'|'ø'=>'o',
        'Ù'|'Ú'|'Û'|'Ü'=>'U','ù'|'ú'|'û'|'ü'=>'u','Ý'|'Ÿ'=>'Y','ý'|'ÿ'=>'y',
        '\u{a0}'|'\u{202f}'=>' ', '’'|'‘'=>'\'',_=>c};
    if (' '..='~').contains(&base){return if bold{BOLD}else{REG}[base as usize-32];}
    match base{'–'=>556,'—'=>1000,'•'=>350,'Œ'=>1000,'œ'=>944,'Æ'=>1000,'æ'=>889,_=>1100}
}
fn text_width(s:&str,size:i32,bold:bool)->f64{
    s.chars().map(|c|f64::from(glyph_width(c,bold))).sum::<f64>()*f64::from(size)/1000.
}
fn wrap_words(s:&str,size:i32,bold:bool,width:i32)->Vec<String>{
    let mut result=Vec::new();let mut line=String::new();
    for word in s.split_whitespace(){
        let proposed=if line.is_empty(){word.to_owned()}else{format!("{line} {word}")};
        if text_width(&proposed,size,bold)<=f64::from(width){line=proposed;continue;}
        if !line.is_empty(){result.push(std::mem::take(&mut line));}
        // Break only a token too wide for an entire line, never ordinary words.
        for c in word.chars(){if !line.is_empty()&&text_width(&line,size,bold)+text_width(&c.to_string(),size,bold)>f64::from(width){result.push(std::mem::take(&mut line));}line.push(c);}
    }
    if !line.is_empty(){result.push(line);}result
}
fn fit_size(value:&str,preferred:i32,min:i32,width:i32,bold:bool)->Result<i32,String>{
    (min..=preferred).rev().find(|&size|text_width(value,size,bold)<=f64::from(width)).ok_or_else(||"Référence trop longue pour une lecture sur ce rouleau. Utilisez le format A4.".into())
}
struct Ticket{stream:String,y:i32,width:i32,margin:i32,page_limit:Option<i32>,pages:Vec<String>}
impl Ticket{
    fn new(width:i32)->Self{Self{stream:"0 g\n".into(),y:0,width,margin:17,page_limit:None,pages:Vec::new()}}
    fn finish_page(&mut self){if self.y<0{self.pages.push(std::mem::replace(&mut self.stream,"0 g\n".into()));self.y=0;}}
    fn usable(&self)->i32{self.width-2*self.margin}
    fn emit(&mut self,x:i32,y:i32,size:i32,bold:bool,value:&str)->Result<(),String>{crate::invoice_pdf::line(&mut self.stream,x,y,size,bold,value).map_err(|e|e.to_string())}
    fn line(&mut self,value:&str,size:i32,bold:bool)->Result<(),String>{
        for line in wrap_words(value,size,bold,self.usable()){
            if self.page_limit.is_some_and(|limit|-self.y+size+3>limit){self.finish_page();}
            self.y-=size+3;self.emit(self.margin,self.y,size,bold,&line)?;
        }Ok(())
    }
    fn center(&mut self,value:&str,size:i32,bold:bool)->Result<(),String>{
        self.y-=size+3;
        let x=((f64::from(self.width)-text_width(value,size,bold))/2.).floor() as i32;
        self.emit(x,self.y,size,bold,value)
    }
    fn rule(&mut self){self.y-=6;writeln!(self.stream,"0 G 0.4 w {} {} m {} {} l S",self.margin,self.y,self.width-self.margin,self.y).unwrap();self.y-=3;}
    fn dates(&mut self,received:&str,due:&str,wide:bool)->Result<(),String>{
        let date=|s:&str|if s.is_empty(){"Non définie".into()}else{crate::order_tools::display_date(s)};
        let (received,due)=(date(received),date(due));
        if wide{
            let col=(self.usable()-8)/2;let x2=self.margin+col+8;
            self.y-=10;self.emit(self.margin,self.y,8,true,"RÉCEPTION")?;self.emit(x2,self.y,8,true,"LIVRAISON")?;
            self.y-=14;let a=fit_size(&received,12,8,col,true)?;let b=fit_size(&due,12,8,col,true)?;
            self.emit(self.margin,self.y,a,true,&received)?;self.emit(x2,self.y,b,true,&due)?;
        }else{
            self.line("RÉCEPTION",8,true)?;self.line(&received,12,true)?;
            self.line("LIVRAISON PRÉVUE",8,true)?;self.line(&due,12,true)?;
        }Ok(())
    }
}
// The same anatomical order as the prescription odontogram: patient's right
// on the left of the ticket. Shade groups contain only their selected teeth.
use crate::dental_catalogue::FDI_ARCHES;
fn shade_groups(teeth:&str,shade:&str,units:&std::collections::BTreeMap<u8,crate::dental_catalogue::ToothUnit>)->Vec<(String,std::collections::BTreeSet<u8>)>{
    let mut groups=Vec::<(String,std::collections::BTreeSet<u8>)>::new();
    let selected=crate::dental_catalogue::selected_teeth(teeth);
    for n in FDI_ARCHES.iter().flatten().copied().filter(|n|selected.contains(n)){
        let value=units.get(&n).map(|u|u.shade.trim()).filter(|s|!s.is_empty()).unwrap_or(shade.trim());
        let label=if value.is_empty(){"—"}else{value};
        if let Some((_,set))=groups.iter_mut().find(|(s,_)|s==label){set.insert(n);}
        else{groups.push((label.to_owned(),std::collections::BTreeSet::from([n])));}
    }
    groups
}
impl Ticket{
    fn fdi_grid(&mut self,shade:&str,teeth:&std::collections::BTreeSet<u8>,wide:bool)->Result<(),String>{
        let left=self.margin;let right=self.width-self.margin;
        // 80 mm: 16 columns of 10 pt or more; 58 mm: two quadrants.
        // A long shade code goes above the grid instead of shrinking the cells.
        let label_width=if wide{29}else{32};
        let inline=text_width(shade,9,true)<=f64::from(label_width-4);
        let start=if inline{left+label_width}else{self.line(&format!("Teinte : {shade}"),9,true)?;left};
        self.y-=5;
        let top=self.y;
        let columns=if wide{16}else{2};
        let cell=f64::from(right-start)/f64::from(columns);
        let rows:Vec<Vec<Vec<String>>>=FDI_ARCHES.iter().map(|arch|{
            if wide{arch.iter().map(|n|if teeth.contains(n){vec![n.to_string()]}else{Vec::new()}).collect()}
            else{arch.chunks(8).map(|q|wrap_words(&q.iter().filter(|n|teeth.contains(n)).map(u8::to_string).collect::<Vec<_>>().join(" "),9,true,(cell-6.).floor() as i32)).collect()}
        }).collect();
        let heights:Vec<i32>=rows.iter().map(|r|if wide{14}else{(r.iter().map(Vec::len).max().unwrap_or(0).max(1) as i32)*12+4}).collect();
        let bottom=top-heights.iter().sum::<i32>();
        writeln!(self.stream,"0 G 0.4 w {left} {bottom} {} {} re S",right-left,top-bottom).unwrap();
        if inline{writeln!(self.stream,"{start} {top} m {start} {bottom} l S").unwrap();
            let x=left+((f64::from(label_width)-text_width(shade,9,true))/2.).floor() as i32;
            self.emit(x,(top+bottom)/2-3,9,true,shade)?;
        }
        for col in 1..columns{
            let x=f64::from(start)+cell*f64::from(col);
            let weight=if col==columns/2{0.9}else{0.4};
            writeln!(self.stream,"{weight} w {x:.3} {top} m {x:.3} {bottom} l S").unwrap();
        }
        let middle=top-heights[0];writeln!(self.stream,"0.4 w {start} {middle} m {right} {middle} l S").unwrap();
        let mut row_top=top;
        for (r,values) in rows.iter().enumerate(){
            for (col,lines) in values.iter().enumerate(){
                let size=if wide{7}else{9};
                for (i,line) in lines.iter().enumerate(){
                    let x=(f64::from(start)+cell*(col as f64+0.5)-text_width(line,size,true)/2.).floor() as i32;
                    let baseline=if wide{row_top-10}else{row_top-12-i as i32*12};
                    self.emit(x,baseline,size,true,line)?;
                }
            }
            row_top-=heights[r];
        }
        self.y=bottom-3;Ok(())
    }
}
fn thermal_page(o:&crate::database::Order,p:Option<&crate::database::Prosthesis>,width:u16)->Result<(i32,i32,String),String>{
    let page_w=(f64::from(width)*72./25.4).round() as i32;
    let mut t=Ticket::new(page_w);
    t.y-=5;t.center("FICHE NAVETTE",8,true)?;
    let size=fit_size(&o.reference,16,8,t.usable(),true)?;
    t.center(&o.reference,size,true)?;t.rule();
    t.dates(&o.received,&o.due,width==80)?;t.rule();
    t.line(&format!("Dr : {}",o.dentist),9,false)?;
    if !o.patient_ref.is_empty(){t.line(&format!("Patient : {}",o.patient_ref),9,false)?;}
    if let Some(p)=p{
        t.line(&p.kind,11,true)?;
        let arch=match crate::dental_catalogue::tooth_configuration(&p.teeth).map(|c|c.arch()){Some("Haut")=>"Maxillaire",Some("Bas")=>"Mandibule",Some(a)=>a,None=>"Arcade non précisée"};
        t.line(&format!("{} · {arch}",p.material),9,false)?;
        let groups=shade_groups(&p.teeth,&p.shade,&p.details.units);
        if groups.is_empty(){
            if !p.teeth.trim().is_empty(){t.line(&format!("FDI : {}",crate::dental_catalogue::format_fdi(&p.teeth)),10,true)?;}
            if !p.shade.is_empty(){t.line(&format!("Teinte : {}",p.shade),12,true)?;}
        }else{
            for (shade,teeth) in &groups{t.fdi_grid(shade,teeth,width==80)?;}
        }
        if !p.details.shade_system.is_empty()&&(!p.shade.is_empty()||p.details.units.values().any(|u|!u.shade.is_empty())){t.line(&p.details.shade_system,8,false)?;}
        for (label,value) in p.details.technical_fields(){if !value.is_empty(){t.line(&format!("{label} : {value}"),9,false)?;}}
        if !p.details.instructions.is_empty(){t.line(&format!("Rem. : {}",p.details.instructions),9,false)?;}
        for (n,u) in &p.details.units{
            if !u.shade.is_empty()||!u.notes.is_empty()||(!u.role.is_empty()&&u.role!="Non précisé"){t.line(&format!("{n} : {} {} {}",u.role,u.shade,u.notes),9,false)?;}
        }
    }else{t.line("Prescription à compléter",10,true)?;}
    if !o.notes.is_empty(){t.line(&format!("Obs. commande : {}",o.notes),9,false)?;}
    t.rule();
    let barcode=symbols(&o.reference).ok().and_then(|s|{
        let modules:usize=s.iter().map(|&i|PATTERNS[i].bytes().map(|b|(b-b'0') as usize).sum::<usize>()).sum();
        let module=(f64::from(t.usable())/(modules+20) as f64).min(1.42);
        (module>=0.70866).then_some((s,modules,module))
    });
    if let Some((symbols,modules,module))=barcode{
        t.y-=28;let mut x=(f64::from(page_w)-(modules+20) as f64*module)/2.+10.*module;
        for i in symbols{for(j,b)in PATTERNS[i].bytes().enumerate(){let w=(b-b'0') as f64*module;if j%2==0{writeln!(t.stream,"{x:.4} {} {w:.4} 24 re f",t.y).unwrap();}x+=w;}}
    }else{t.center("Code-barres indisponible",8,false)?;}
    let height=-t.y+12;
    if height>2800{return Err("Ticket trop long : consultez les instructions complètes dans la prescription enregistrée.".into());}
    Ok((page_w,height,format!("q 1 0 0 1 0 {height} cm\n{}Q\n",t.stream)))
}
pub fn thermal_pdf(o:&crate::database::Order,items:&[crate::database::Prosthesis],width:u16)->Result<Vec<u8>,String>{
    if !matches!(width,58|80){return Err("Largeur thermique invalide.".into());}
    let mut pages=Vec::new();
    for i in 0..items.len().max(1){pages.push(thermal_page(o,items.get(i),width)?);}
    crate::invoice_pdf::encode_sized_pages(pages).map_err(|e|e.to_string())
}
pub fn export_thermal(db:&Path,o:&crate::database::Order,items:&[crate::database::Prosthesis],width:u16)->Result<PathBuf,String>{
    let bytes=thermal_pdf(o,items,width)?;
    let dir=crate::case_files::ensure(db,o.id,&o.reference)?.join("01_Prescription");
    for n in 0..10000{let p=dir.join(format!("Ticket-{}-{width}mm-{n}.pdf",o.id));match std::fs::OpenOptions::new().write(true).create_new(true).open(&p){
        Ok(mut f)=>{if let Err(e)=f.write_all(&bytes).and_then(|_|f.sync_all()){drop(f);let _=std::fs::remove_file(&p);return Err(e.to_string());}return Ok(p);},
        Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e.to_string())
    }}
    Err("Trop de tickets.".into())
}
#[cfg(test)]mod thermal_tests{
    use super::*;
    #[test]fn shade_groups_keep_positions_and_overrides(){
        use crate::dental_catalogue::ToothUnit;
        let units=std::collections::BTreeMap::from([(27,ToothUnit{shade:"A2".into(),..Default::default()})]);
        let groups=shade_groups("26 27 48","A1",&units);
        assert_eq!(groups.len(),2);
        assert_eq!(groups[0],("A1".into(),std::collections::BTreeSet::from([26,48])));
        assert_eq!(groups[1],("A2".into(),std::collections::BTreeSet::from([27])));
        assert_eq!(FDI_ARCHES[0][13],26);assert_eq!(FDI_ARCHES[0][14],27);assert_eq!(FDI_ARCHES[1][0],48);
        for (width,wide) in [(164,false),(227,true)]{
            let mut ticket=Ticket::new(width);
            for (shade,teeth) in &groups{ticket.fdi_grid(shade,teeth,wide).unwrap();}
            assert!(ticket.y<0);
            assert!(ticket.stream.contains("\\062\\066"));
            assert!(ticket.stream.contains("\\062\\067"));
            assert!(ticket.stream.contains("\\064\\070"));
        }
    }
    #[test]fn reference_and_words_fit(){
        let r="NOV-2026-000004";
        for w in [130,193]{let size=fit_size(r,16,8,w,true).unwrap();assert!(text_width(r,size,true)<=f64::from(w));}
        assert_eq!(wrap_words("VITA Classical A2",9,true,130),vec!["VITA Classical A2"]);
        assert_eq!(wrap_words("Bridge sur implants",11,true,193),vec!["Bridge sur implants"]);
        assert!(wrap_words("Un mot particulièrement long",9,false,60).iter().all(|l|text_width(l,9,false)<=60.));
    }
    #[test]
    fn long_a4_navette_keeps_every_line_above_the_footer() {
        let order=crate::database::Order{id:1,reference:"TEST-1".into(),dentist:"Test".into(),dentist_id:1,patient_id:None,
            received:"2026-12-09".into(),due:String::new(),notes:"Exemple ".repeat(1200)+"FIN",
            patient_ref:String::new(),status:"empty".into(),overdue:false,today:false,total:0,delivered:0};
        let bytes=navette_pdf(&order,&[]).unwrap();
        let pdf=String::from_utf8_lossy(&bytes);
        let pages:Vec<_>=pdf.split("q 1 0 0 1 28 812 cm").skip(1).collect();
        assert!(pages.len()>1);
        let mut words=0;
        for page in &pages {
            let (body,footer)=page.split_once("Q\n").unwrap();
            for line in body.lines().filter(|l|l.starts_with("BT ")) {
                let baseline:i32=line.split_whitespace().nth(9).unwrap().parse().unwrap();
                assert!((-750..0).contains(&baseline));
            }
            words+=body.matches(r"\105\170\145\155\160\154\145").count();
            assert!(footer.contains("21 re f"));
        }
        assert_eq!(words,1200);
        assert!(pages.last().unwrap().contains(r"\106\111\116"));
    }
    #[test]fn roll_geometry_and_dates(){
        let o=crate::database::Order{id:42,reference:"CMD-0042".into(),dentist:"Dr Exemple".into(),dentist_id:1,patient_id:None,received:"2026-12-09".into(),due:"2026-12-16".into(),notes:"".into(),patient_ref:"PAT-012".into(),status:"empty".into(),overdue:false,today:false,total:0,delivered:0};
        for (width,points) in [(58,164),(80,227)]{
            let (_,_,stream)=thermal_page(&o,None,width).unwrap();
            assert!(stream.contains("/F2 12 Tf"));
            assert!(stream.contains("\\060\\071\\057\\061\\062\\057\\062\\060\\062\\066"));
            assert!(stream.contains("\\061\\066\\057\\061\\062\\057\\062\\060\\062\\066"));
            let bytes=thermal_pdf(&o,&[],width).unwrap();
            assert!(String::from_utf8_lossy(&bytes).contains(&format!("/MediaBox [0 0 {points} ")));
        }
        assert!(thermal_pdf(&o,&[],60).is_err());
    }
}
