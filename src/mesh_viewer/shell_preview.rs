//! Bounded CPU surface rasterizer for a future isolated Windows shell bridge.
//! No Iced/wgpu initialization, writes to source, network, or database access.
//! The private worker emits PNG on stdout only; an eventual COM bridge must
//! impose a process timeout and consume at most the documented output size.
use super::{Mesh,Source,Format};
const MAX_FILE:u64=32*1024*1024;
const MAX_SIZE:u32=512;
const MAX_FACES:usize=650_000;
const MAX_PIXELS_TESTED:usize=32_000_000;
pub(crate) fn render(mesh:&Mesh,size:u32,yaw:f32,pitch:f32)->Result<Vec<u8>,String>{
    if !(32..=MAX_SIZE).contains(&size)||!yaw.is_finite()||!pitch.is_finite()||mesh.triangles().len()>MAX_FACES{return Err("Preview limits".into());}
    let n=size as usize;let mut image=vec![0u8;n*n*4];let mut depth=vec![f32::NEG_INFINITY;n*n];
    let (sy,cy)=yaw.sin_cos();let (sp,cp)=pitch.sin_cos();
    let points:Vec<[f32;3]>=mesh.positions().iter().map(|&p|{
        let [x,y,z]=mesh.display_position(p);let d=x*sy+z*cy;
        [x*cy-z*sy,y*cp-d*sp,y*sp+d*cp]
    }).collect();
    let extent=points.iter().flat_map(|p|[p[0].abs(),p[1].abs()]).fold(0.,f32::max);
    if extent<=0.||!extent.is_finite(){return Err("Preview projection".into());}
    let scale=size as f32*0.43/extent;let center=(size as f32-1.)*0.5;
    let projected:Vec<_>=points.iter().map(|p|[center+p[0]*scale,center-p[1]*scale,p[2]]).collect();
    let edge=|a:[f32;3],b:[f32;3],x:f32,y:f32|(b[0]-a[0])*(y-a[1])-(b[1]-a[1])*(x-a[0]);
    let mut work=0usize;
    for face in mesh.triangles(){
        let ids=face.map(|v|v as usize);let [a,b,c]=ids.map(|i|projected[i]);
        let area=edge(a,b,c[0],c[1]);if area.abs()<0.00001{continue;}
        let lo=|axis:usize|a[axis].min(b[axis]).min(c[axis]).floor().clamp(0.,(size-1) as f32) as usize;
        let hi=|axis:usize|a[axis].max(b[axis]).max(c[axis]).ceil().clamp(0.,(size-1) as f32) as usize;
        let (x0,x1,y0,y1)=(lo(0),hi(0),lo(1),hi(1));
        work=work.saturating_add((x1-x0+1)*(y1-y0+1));if work>MAX_PIXELS_TESTED{return Err("Preview work limit".into());}
        let [p,q,r]=ids.map(|i|points[i]);let u=std::array::from_fn::<_,3,_>(|i|q[i]-p[i]);let v=std::array::from_fn::<_,3,_>(|i|r[i]-p[i]);
        let normal=[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];
        let len=normal.iter().map(|v|v*v).sum::<f32>().sqrt();if len<=0.||!len.is_finite(){continue;}
        let light=0.44+0.56*((normal[0]*-0.32+normal[1]*0.43+normal[2]*0.84)/len).abs().min(1.);
        let colors=mesh.colors().map(|colors|ids.map(|i|colors[i])).unwrap_or([[222,212,189];3]);
        for y in y0..=y1{for x in x0..=x1{
            let (px,py)=(x as f32+0.5,y as f32+0.5);
            let weights=[edge(b,c,px,py)/area,edge(c,a,px,py)/area,edge(a,b,px,py)/area];
            if weights.iter().any(|&w|w<0.){continue;}
            let z=weights[0]*a[2]+weights[1]*b[2]+weights[2]*c[2];let at=y*n+x;
            if z<=depth[at]{continue;}depth[at]=z;
            for k in 0..3{image[at*4+k]=(light*(0..3).map(|i|weights[i]*f32::from(colors[i][k])).sum::<f32>()).clamp(0.,255.) as u8;}
            image[at*4+3]=255;
        }}
    }
    Ok(image)
}
/// --viewer-preview <file> <size> [yaw pitch]. Strictly opt-in, no shell
/// registration in this batch. The caller owns the pipe and process lifetime.
pub(crate) fn worker_entry()->Option<i32>{
    let mut args=std::env::args_os().skip(1);let mode=args.next()?;
    if mode=="--viewer-preview-stream"{return Some(if stream_worker(args).is_ok(){0}else{2});}
    if mode!="--viewer-preview"{return None;}
    let result=(||->Result<(),String>{
        let path=std::path::PathBuf::from(args.next().ok_or("Missing source")?);
        let size=args.next().and_then(|v|v.to_str()?.parse::<u32>().ok()).filter(|v|(32..=MAX_SIZE).contains(v)).ok_or("Invalid size")?;
        let yaw=args.next().map(|v|v.to_str().and_then(|s|s.parse::<f32>().ok()).ok_or("Invalid angle")).transpose()?.unwrap_or(0.65);
        let pitch=args.next().map(|v|v.to_str().and_then(|s|s.parse::<f32>().ok()).ok_or("Invalid angle")).transpose()?.unwrap_or(0.38);
        if args.next().is_some()||!yaw.is_finite()||!pitch.is_finite(){return Err("Invalid preview arguments".into());}
        // Do not register or automatically preview medical .dcm/DICOM.
        if !matches!(Format::from_name(path.to_str().ok_or("Invalid path")?),Some(Format::Stl|Format::Obj|Format::Ply)){return Err("Unsupported preview format".into());}
        let source=Source::read_local(&path,MAX_FILE)?;let mesh=super::parse(&source)?;drop(source);
        let pixels=render(&mesh,size,yaw,pitch)?;
        use image::ImageEncoder;
        image::codecs::png::PngEncoder::new(std::io::stdout().lock()).write_image(&pixels,size,size,image::ColorType::Rgba8).map_err(|e|e.to_string())?;
        Ok(())
    })();
    Some(if result.is_ok(){0}else{2})
}
/// Shell stream worker: input is a bounded byte stream, output is exactly
/// size*size*4 bytes of top-down BGRA with binary alpha. No path, temporary
/// file, or decoder in the COM host. Do not accept DICOM or external resources.
fn parse_stream(bytes:&[u8])->Result<Mesh,String>{
    if bytes.is_empty()||bytes.len() as u64>MAX_FILE{return Err("Preview input limits".into());}
    let binary=bytes.get(80..84).and_then(|b|<[u8;4]>::try_from(b).ok()).map(u32::from_le_bytes)
        .is_some_and(|n|n>0&&84+50*u64::from(n)==bytes.len() as u64);
    if binary||bytes.starts_with(b"solid"){return super::stl::parse(bytes);}
    if bytes.starts_with(b"ply\n")||bytes.starts_with(b"ply\r\n"){return super::ply::parse(bytes);}
    if bytes.is_ascii()&&bytes.split(|&b|b==b'\n').any(|line|line.split(|b|b.is_ascii_whitespace()).find(|s|!s.is_empty())==Some(b"v".as_slice())){
        return super::obj::parse(bytes);
    }
    Err("Unsupported preview stream".into())
}
fn stream_worker(mut args:impl Iterator<Item=std::ffi::OsString>)->Result<(),String>{
    use std::io::{Read,Write};
    let size=args.next().and_then(|v|v.to_str()?.parse::<u32>().ok()).filter(|v|(32..=MAX_SIZE).contains(v)).ok_or("Invalid size")?;
    if args.next().is_some(){return Err("Invalid stream arguments".into());}
    let mut bytes=Vec::new();
    std::io::stdin().lock().take(MAX_FILE+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    let mesh=parse_stream(&bytes)?;drop(bytes);
    let mut pixels=render(&mesh,size,0.65,0.38)?;
    for pixel in pixels.chunks_exact_mut(4){pixel.swap(0,2);}
    std::io::stdout().lock().write_all(&pixels).map_err(|e|e.to_string())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn stream_recognizes_obj_without_path(){
        let m=parse_stream(b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        assert_eq!(m.triangles().len(),1);
        assert!(parse_stream(b"<HPS/>").is_err());
        assert!(parse_stream(b"DICM").is_err());
    }
    #[test]fn solid_transparent_background_and_view_dependence(){
        let m=Mesh::new(vec![[0.,0.,0.],[1.,0.,0.],[0.,1.,0.],[0.,0.,1.]],vec![[0,1,2],[0,2,3],[0,3,1],[1,3,2]]).unwrap();
        let a=render(&m,128,0.65,0.38).unwrap();let b=render(&m,128,1.1,0.38).unwrap();
        assert_eq!(a.len(),128*128*4);assert!(a.chunks_exact(4).any(|p|p[3]==255));assert_eq!(a[3],0);assert_ne!(a,b);
        assert!(render(&m,513,0.,0.).is_err());assert!(render(&m,128,f32::NAN,0.).is_err());
    }
}
