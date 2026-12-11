//! Bounded Wavefront OBJ geometry subset. Material libraries and external
//! resources are deliberately ignored. Retain complete bounded face UVs for optional local texture selection.
use super::{Mesh,MAX_SOURCE_BYTES,MAX_VERTICES,MAX_TRIANGLES,MAX_CURVE_SEGMENTS};
const INVALID:&str="Structure OBJ invalide ou non prise en charge.";
const MAX_LINE:usize=16*1024;
const MAX_FACE_VERTICES:usize=4096;

fn index(raw:&str,count:usize)->Result<u32,String>{
    let index=raw.parse::<i64>().map_err(|_|INVALID)?;
    if index==0{return Err(INVALID.into());}
    let resolved=if index>0{index-1}else{count as i64+index};
    if resolved<0||resolved as usize>=count{return Err(INVALID.into());}
    Ok(resolved as u32)
}

fn vertex_index(token:&str,count:usize)->Result<u32,String>{index(token.split('/').next().ok_or(INVALID)?,count)}
fn uv_index(token:&str,count:usize)->Option<usize>{index(token.split('/').nth(1)?,count).ok().map(|i|i as usize)}
pub(super) fn parse(bytes:&[u8])->Result<Mesh,String>{
    if bytes.is_empty()||bytes.len() as u64>MAX_SOURCE_BYTES||!bytes.is_ascii(){return Err(INVALID.into());}
    let mut positions=Vec::<[f64;3]>::new();
    let mut triangles=Vec::<[u32;3]>::new();
    let mut curves=Vec::<[u32;2]>::new();
    let mut colors:Option<Vec<[u8;3]>>=None;
    let mut texcoords=Vec::<Option<[f32;2]>>::new();
    let mut face_uv=Some(Vec::<[[f32;2];3]>::new());
    let mut splines=super::spline::Parser::default();
    for line in bytes.split(|&b|b==b'\n'){
        if line.len()>MAX_LINE{return Err(INVALID.into());}
        let line=std::str::from_utf8(line).map_err(|_|INVALID)?;
        let mut words=line.split_ascii_whitespace();
        let Some(kind)=words.next()else{continue};
        if splines.record(kind,words.clone(),&positions,curves.len()){continue;}
        match kind{
            "#"=>continue,
            "v"=>{
                let mut values=[0.0;3];
                for value in &mut values{*value=words.next().ok_or(INVALID)?.parse::<f64>().map_err(|_|INVALID)?;}
                if !values.iter().all(|v|v.is_finite()){return Err(INVALID.into());}
                if positions.len()>=MAX_VERTICES{return Err("Trop de sommets OBJ.".into());}
                // Widely used OBJ vertex-color extension: v x y z r g b, RGB in [0,1].
                let rgb=if let Some(first)=words.next(){
                    let mut rgb=[0u8;3];
                    for (i,token) in [Some(first),words.next(),words.next()].into_iter().enumerate(){
                        let v=token.ok_or(INVALID)?.parse::<f64>().map_err(|_|INVALID)?;
                        if !(0.0..=1.0).contains(&v){return Err(INVALID.into());}
                        rgb[i]=(v*255.0).round() as u8;
                    }
                    if words.next().is_some(){return Err(INVALID.into());}
                    Some(rgb)
                }else{None};
                if rgb.is_some()&&colors.is_none(){colors=Some(vec![[222,212,189];positions.len()]);}
                if let Some(colors)=&mut colors{colors.push(rgb.unwrap_or([222,212,189]));}
                positions.try_reserve(1).map_err(|_|"Mémoire insuffisante.")?;
                positions.push(values);
            },
            "vt"=>{
                if texcoords.len()<MAX_VERTICES{
                    let uv=words.next().and_then(|u|u.parse::<f32>().ok())
                        .zip(words.next().and_then(|v|v.parse::<f32>().ok()))
                        .map(|(u,v)|[u,v]).filter(|p|p.iter().all(|v|v.is_finite()&&v.abs()<=1000.0));
                    texcoords.push(uv);
                }else{face_uv=None;}
            },
            "f"=>{
                let mut face=Vec::new();
                let mut uv=Vec::new();
                for token in words{
                    if face.len()>=MAX_FACE_VERTICES{return Err("Face OBJ hors limites.".into());}
                    face.try_reserve(1).map_err(|_|"Mémoire insuffisante.")?;
                    face.push(vertex_index(token,positions.len())?);
                    if face_uv.is_some(){uv.push(uv_index(token,texcoords.len()).and_then(|i|texcoords[i]));}
                }
                if face.len()<3{return Err(INVALID.into());}
                let needed=face.len()-2;
                if needed>MAX_TRIANGLES.saturating_sub(triangles.len()){return Err("Trop de triangles OBJ.".into());}
                triangles.try_reserve(needed).map_err(|_|"Mémoire insuffisante.")?;
                // Preserve listed winding. Fan triangulation is a display
                // convenience, not a claim that non-planar polygons are valid.
                for i in 1..face.len()-1{triangles.push([face[0],face[i],face[i+1]]);}
                if uv.len()!=face.len()||uv.iter().any(Option::is_none)||triangles.len()>super::texture::MAX_TEXTURE_TRIANGLES{face_uv=None;}
                if let Some(all)=&mut face_uv{
                    for i in 1..face.len()-1{all.push([uv[0].unwrap(),uv[i].unwrap(),uv[i+1].unwrap()]);}
                }
            },
            "l"=>{
                let mut previous=None;
                let mut count=0usize;
                for token in words{
                    let current=vertex_index(token,positions.len())?;
                    if let Some(last)=previous{
                        if last!=current{
                            if curves.len()>=MAX_CURVE_SEGMENTS{return Err("Trop de segments OBJ.".into());}
                            curves.push([last,current]);
                        }
                    }
                    previous=Some(current);count+=1;
                }
                if count<2{return Err(INVALID.into());}
            },
            // External references are never evaluated.
            "vn"|"o"|"g"|"s"|"usemtl"|"mtllib"=>{},
            _=>{},
        }
    }
    let warning=splines.finish(&mut positions,&mut curves);
    if let Some(rgb)=&mut colors{rgb.resize(positions.len(),[222,212,189]);}
    let mut mesh=Mesh::new(positions,triangles)?.with_curves(curves)?;
    mesh.curve_warning=warning;
    if let Some(colors)=colors{mesh=mesh.with_colors(colors)?;}
    if let Some(uv)=face_uv{if !uv.is_empty(){mesh=mesh.with_uv(uv)?;}}
    Ok(mesh)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn parses_polygon_and_relative_indices(){
        let input=b"v 10 20 30\nv 11 20 30\nv 11 21 30\nv 10 21 30\nf -4 -3 -2 -1\n";
        let mesh=parse(input).unwrap();
        assert_eq!(mesh.triangles(),&[[0,1,2],[0,2,3]]);
        assert_eq!(mesh.bounds().min,[10.,20.,30.]);
    }
    #[test]fn accepts_texture_normal_faces_without_loading_resources(){
        let input=b"mtllib outside.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvn 0 0 1\nf 1/1/1 2/1/1 3/1/1\n";
        assert_eq!(parse(input).unwrap().triangles(),&[[0,1,2]]);
    }
    #[test]fn preserves_uv_seams_and_relative_indices(){
        let input=b"v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\nvt 0.5 0.5\nf 1/1 2/2 3/3\nf 1/-1 3/-2 2/-3\n";
        let mesh=parse(input).unwrap();
        assert_eq!(mesh.uv().unwrap()[0],[[0.,0.],[1.,0.],[0.,1.]]);
        assert_eq!(mesh.uv().unwrap()[1][0],[0.5,0.5]);
        assert_eq!(mesh.positions().len(),3);
        assert!(parse(b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3").unwrap().uv().is_none());
    }
    #[test]fn embedded_rgb_and_polyline_indices(){
        let input=b"v 0 0 0 1 0 0\nv 1 0 0 0 0.5 1\nv 0 1 0\nf 1 2 3\nl 1 2 -1\n";
        let mesh=parse(input).unwrap();
        assert_eq!(mesh.colors().unwrap(),&[[255,0,0],[0,128,255],[222,212,189]]);
        assert_eq!(mesh.curves(),&[[0,1],[1,2]]);
        assert!(parse(b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\nl 1 4").is_err());
    }
    #[test]fn spline_sampling_keeps_obj_relative_indices_and_uv_faces(){
        let mesh=parse(b"v 0 0 0\nv 0 2 0\nv 2 2 0\nv 2 0 0\ncstype bezier\ndeg 3\ncurv 0 1 1 2 3 4\nparm u 0 1\nend\nf -4 -3 -2\n").unwrap();
        assert_eq!(mesh.triangles(),&[[0,1,2]]);
        assert_eq!(mesh.curves().len(),24);
        assert_eq!(mesh.positions()[16],[1.,1.5,0.]);
        assert!(!mesh.curve_warning);
        let mesh=parse(b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\ncstype rat bspline\ndeg 3\ncurv 0 1 1 2 3\nend\n").unwrap();
        assert!(mesh.curves().is_empty());assert!(mesh.curve_warning);
    }
    #[test]fn rejects_bad_indices_nonfinite_and_limits(){
        for input in [b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 0 2 3".as_slice(),b"v NaN 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3",b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 4"]{assert!(parse(input).is_err());}
        assert!(parse(b"v 0 0 0\nv 1 0 0\nv 0 1 0").is_err());
    }
}
