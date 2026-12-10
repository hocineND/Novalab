//! Strict bounded PLY 1.0 triangle-mesh subset. No external resources.
use super::{Mesh,MAX_SOURCE_BYTES,MAX_VERTICES,MAX_TRIANGLES};
const INVALID:&str="Structure PLY invalide ou non prise en charge.";
#[derive(Clone,Copy,PartialEq,Eq)]
enum Encoding{Ascii,Little,Big}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Scalar{I8,U8,I16,U16,I32,U32,F32,F64}
impl Scalar{
    fn parse(s:&str)->Result<Self,String>{Ok(match s{
        "char"|"int8"=>Self::I8,"uchar"|"uint8"=>Self::U8,"short"|"int16"=>Self::I16,"ushort"|"uint16"=>Self::U16,
        "int"|"int32"=>Self::I32,"uint"|"uint32"=>Self::U32,"float"|"float32"=>Self::F32,"double"|"float64"=>Self::F64,_=>return Err(INVALID.into())
    })}
    fn integer(self)->bool{!matches!(self,Self::F32|Self::F64)}
    fn width(self)->usize{match self{Self::I8|Self::U8=>1,Self::I16|Self::U16=>2,Self::I32|Self::U32|Self::F32=>4,Self::F64=>8}}
}
#[derive(Clone)]
enum Property{Scalar(Scalar,String),List(Scalar,Scalar,String)}
impl Property{fn name(&self)->&str{match self{Self::Scalar(_,s)|Self::List(_,_,s)=>s}}}
struct Element{count:usize,properties:Vec<Property>}
struct Header{encoding:Encoding,vertex:Element,face:Element,offset:usize}
fn header(bytes:&[u8])->Result<Header,String>{
    let mut offset=0usize;let mut encoding=None;let mut elements:Vec<(String,Element)>=Vec::new();
    loop{
        let prefix=bytes.get(offset..bytes.len().min(64*1024)).ok_or(INVALID)?;
        let end=prefix.iter().position(|&b|b==b'\n').ok_or(INVALID)?;
        if end>4096{return Err(INVALID.into());}
        let line=std::str::from_utf8(&prefix[..end]).map_err(|_|INVALID)?;
        let first=offset==0;offset+=end+1;
        if first{if line.trim_end_matches('\r')!="ply"{return Err(INVALID.into());}continue;}
        let words:Vec<_>=line.split_ascii_whitespace().collect();
        match words.as_slice(){
            ["comment",..]|["obj_info",..]=>{},
            ["format",kind,"1.0"] if encoding.is_none()&&elements.is_empty()=>encoding=Some(match *kind{"ascii"=>Encoding::Ascii,"binary_little_endian"=>Encoding::Little,"binary_big_endian"=>Encoding::Big,_=>return Err(INVALID.into())}),
            ["element",name,count] if encoding.is_some()=>{
                let limit=match *name{"vertex" if elements.is_empty()=>MAX_VERTICES,"face" if elements.len()==1=>MAX_TRIANGLES,_=>return Err(INVALID.into())};
                let count=count.parse::<usize>().map_err(|_|INVALID)?;
                if count==0||count>limit{return Err(INVALID.into());}
                elements.push((name.to_string(),Element{count,properties:Vec::new()}));
            },
            ["property",kind,name]=>{
                let e=&mut elements.last_mut().ok_or(INVALID)?.1;
                add(e,Property::Scalar(Scalar::parse(kind)?,name.to_string()))?;
            },
            ["property","list",count,kind,name]=>{
                let e=&mut elements.last_mut().ok_or(INVALID)?.1;
                let count=Scalar::parse(count)?;let kind=Scalar::parse(kind)?;
                if !count.integer()||!kind.integer(){return Err(INVALID.into());}
                add(e,Property::List(count,kind,name.to_string()))?;
            },
            ["end_header"]=>break,
            _=>return Err(INVALID.into())
        }
    }
    if elements.len()!=2{return Err(INVALID.into());}
    let face=elements.pop().ok_or(INVALID)?.1;let vertex=elements.pop().ok_or(INVALID)?.1;
    if vertex.properties.iter().any(|p|matches!(p,Property::List(..))){return Err(INVALID.into());}
    for axis in ["x","y","z"]{if !vertex.properties.iter().any(|p|p.name()==axis){return Err(INVALID.into());}}
    let channels=vertex.properties.iter().filter(|p|matches!(p.name(),"red"|"green"|"blue")).count();
    if channels!=0&&channels!=3{return Err(INVALID.into());}
    if vertex.properties.iter().any(|p|matches!(p.name(),"red"|"green"|"blue")&&!matches!(p,Property::Scalar(Scalar::U8,_))){return Err(INVALID.into());}
    if face.properties.iter().filter(|p|matches!(p,Property::List(_,_,name) if name=="vertex_indices"||name=="vertex_index")).count()!=1||
        face.properties.iter().any(|p|matches!(p,Property::List(_,_,name) if name!="vertex_indices"&&name!="vertex_index")){return Err(INVALID.into());}
    Ok(Header{encoding:encoding.ok_or(INVALID)?,vertex,face,offset})
}
fn add(e:&mut Element,p:Property)->Result<(),String>{
    if e.properties.len()>=32||p.name().len()>64||e.properties.iter().any(|x|x.name()==p.name()){return Err(INVALID.into());}
    e.properties.push(p);Ok(())
}
enum Body<'a>{Ascii(std::str::SplitAsciiWhitespace<'a>),Binary(&'a [u8],bool)}
impl Body<'_>{
    fn scalar(&mut self,kind:Scalar)->Result<f64,String>{
        let value=match self{
            Self::Ascii(tokens)=>{
                let t=tokens.next().ok_or(INVALID)?;
                if t.len()>128{return Err(INVALID.into());}
                match kind{
                    Scalar::I8=>t.parse::<i8>().map(f64::from).map_err(|_|INVALID)?,
                    Scalar::U8=>t.parse::<u8>().map(f64::from).map_err(|_|INVALID)?,
                    Scalar::I16=>t.parse::<i16>().map(f64::from).map_err(|_|INVALID)?,
                    Scalar::U16=>t.parse::<u16>().map(f64::from).map_err(|_|INVALID)?,
                    Scalar::I32=>t.parse::<i32>().map(f64::from).map_err(|_|INVALID)?,
                    Scalar::U32=>t.parse::<u32>().map(f64::from).map_err(|_|INVALID)?,
                    Scalar::F32=>t.parse::<f32>().map(f64::from).map_err(|_|INVALID)?,
                    Scalar::F64=>t.parse::<f64>().map_err(|_|INVALID)?,
                }
            },
            Self::Binary(rest,little)=>{
                let n=kind.width();let b=rest.get(..n).ok_or(INVALID)?;*rest=&rest[n..];
                let mut a=[0u8;8];a[..n].copy_from_slice(b);if !*little{a[..n].reverse();}
                let u=u64::from_le_bytes(a);
                match kind{
                    Scalar::I8=>(u as i8) as f64,Scalar::U8=>(u as u8) as f64,
                    Scalar::I16=>(u as i16) as f64,Scalar::U16=>(u as u16) as f64,
                    Scalar::I32=>(u as i32) as f64,Scalar::U32=>(u as u32) as f64,
                    Scalar::F32=>f64::from(f32::from_bits(u as u32)),Scalar::F64=>f64::from_bits(u)
                }
            }
        };
        if !value.is_finite(){return Err(INVALID.into());}Ok(value)
    }
    fn finished(&mut self)->bool{match self{Self::Ascii(t)=>t.next().is_none(),Self::Binary(b,_)=>b.is_empty()}}
}
pub(super) fn parse(bytes:&[u8])->Result<Mesh,String>{
    if bytes.is_empty()||bytes.len() as u64>MAX_SOURCE_BYTES{return Err(INVALID.into());}
    let h=header(bytes)?;let payload=&bytes[h.offset..];
    // Check a conservative lower bound before reserving any geometry buffers.
    let min_vertex=h.vertex.properties.iter().map(|p|match p{Property::Scalar(t,_)=>if h.encoding==Encoding::Ascii{1}else{t.width()},_=>0}).sum::<usize>();
    let min_face=h.face.properties.iter().map(|p|match p{Property::Scalar(t,_)=>if h.encoding==Encoding::Ascii{1}else{t.width()},Property::List(n,t,_)=>if h.encoding==Encoding::Ascii{4}else{n.width()+3*t.width()}}).sum::<usize>();
    if h.vertex.count*min_vertex+h.face.count*min_face>payload.len(){return Err(INVALID.into());}
    let mut body=match h.encoding{
        Encoding::Ascii=>{if !payload.is_ascii(){return Err(INVALID.into());}Body::Ascii(std::str::from_utf8(payload).map_err(|_|INVALID)?.split_ascii_whitespace())},
        Encoding::Little=>Body::Binary(payload,true),Encoding::Big=>Body::Binary(payload,false)
    };
    let has_colors=h.vertex.properties.iter().any(|p|p.name()=="red");
    let mut positions=Vec::new();let mut triangles=Vec::new();let mut colors=Vec::new();
    positions.try_reserve_exact(h.vertex.count).map_err(|_|"Mémoire insuffisante.")?;
    triangles.try_reserve_exact(h.face.count).map_err(|_|"Mémoire insuffisante.")?;
    if has_colors{colors.try_reserve_exact(h.vertex.count).map_err(|_|"Mémoire insuffisante.")?;}
    for _ in 0..h.vertex.count{
        let mut xyz=[0.;3];let mut rgb=[0;3];
        for p in &h.vertex.properties{
            let Property::Scalar(t,name)=p else{return Err(INVALID.into());};
            let value=body.scalar(*t)?;
            match name.as_str(){"x"=>xyz[0]=value,"y"=>xyz[1]=value,"z"=>xyz[2]=value,"red"=>rgb[0]=value as u8,"green"=>rgb[1]=value as u8,"blue"=>rgb[2]=value as u8,_=>{}}
        }
        positions.push(xyz);if has_colors{colors.push(rgb);}
    }
    for _ in 0..h.face.count{
        let mut triangle=[0;3];
        for p in &h.face.properties{
            match p{
                Property::Scalar(t,_)=>{body.scalar(*t)?;},
                Property::List(n,t,_)=>{
                    if body.scalar(*n)?!=3.{return Err("PLY : seules les faces triangulaires sont prises en charge.".into());}
                    for i in &mut triangle{
                        let value=body.scalar(*t)?;
                        if value<0.||value>=h.vertex.count as f64{return Err(INVALID.into());}
                        *i=value as u32;
                    }
                }
            }
        }
        triangles.push(triangle);
    }
    if !body.finished(){return Err(INVALID.into());}
    let mesh=Mesh::new(positions,triangles)?;
    if has_colors{mesh.with_colors(colors)}else{Ok(mesh)}
}
#[cfg(test)]
mod tests{
    use super::*;
    const HEADER:&str="ply\nformat ascii 1.0\nelement vertex 3\nproperty double x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n";
    const DATA:&str="0 0 0 255 0 0\n1 0 0 0 255 0\n0 1 0 0 0 255\n3 0 1 2\n";
    #[test]fn ascii_and_binary_color(){
        let a=parse(format!("{HEADER}{DATA}").as_bytes()).unwrap();
        assert_eq!(a.colors().unwrap(),&[[255,0,0],[0,255,0],[0,0,255]]);
        for little in [true,false]{
            let encoding=if little{"binary_little_endian"}else{"binary_big_endian"};
            let mut b=HEADER.replace("ascii",encoding).into_bytes();
            for (p,c) in a.positions().iter().zip(a.colors().unwrap()){
                b.extend_from_slice(&if little{p[0].to_le_bytes()}else{p[0].to_be_bytes()});
                for v in [p[1] as f32,p[2] as f32]{b.extend_from_slice(&if little{v.to_le_bytes()}else{v.to_be_bytes()});}
                b.extend_from_slice(c);
            }
            b.push(3);for i in [0i32,1,2]{b.extend_from_slice(&if little{i.to_le_bytes()}else{i.to_be_bytes()});}
            let mesh=parse(&b).unwrap();assert_eq!(mesh.positions(),a.positions());assert_eq!(mesh.colors(),a.colors());assert_eq!(mesh.triangles(),a.triangles());
            b.pop();assert!(parse(&b).is_err());
        }
    }
    #[test]fn rejects_invalid_counts_and_indices(){
        for data in [DATA.replace("3 0 1 2","255 0 1 2"),DATA.replace("3 0 1 2","3 0 1 -1"),DATA.replace("255 0 0","256 0 0"),DATA.replace("0 0 0 255","NaN 0 0 255"),format!("{DATA}unexpected")]{assert!(parse(format!("{HEADER}{data}").as_bytes()).is_err());}
        assert!(parse(format!("{}{DATA}",HEADER.replace("vertex 3","vertex 2000001")).as_bytes()).is_err());
    }
}
