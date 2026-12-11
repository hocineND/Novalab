//! Bounded Wavefront OBJ geometry subset. Material libraries and external
//! resources are deliberately ignored; only vertices and polygon faces render.
use super::{Mesh,MAX_SOURCE_BYTES,MAX_VERTICES,MAX_TRIANGLES};
const INVALID:&str="Structure OBJ invalide ou non prise en charge.";
const MAX_LINE:usize=16*1024;
const MAX_FACE_VERTICES:usize=4096;

fn vertex_index(token:&str,count:usize)->Result<u32,String>{
    let raw=token.split('/').next().ok_or(INVALID)?;
    let index=raw.parse::<i64>().map_err(|_|INVALID)?;
    if index==0{return Err(INVALID.into());}
    let resolved=if index>0{index-1}else{count as i64+index};
    if resolved<0||resolved as usize>=count{return Err(INVALID.into());}
    Ok(resolved as u32)
}

pub(super) fn parse(bytes:&[u8])->Result<Mesh,String>{
    if bytes.is_empty()||bytes.len() as u64>MAX_SOURCE_BYTES||!bytes.is_ascii(){return Err(INVALID.into());}
    let mut positions=Vec::<[f64;3]>::new();
    let mut triangles=Vec::<[u32;3]>::new();
    for line in bytes.split(|&b|b==b'\n'){
        if line.len()>MAX_LINE{return Err(INVALID.into());}
        let line=std::str::from_utf8(line).map_err(|_|INVALID)?;
        let mut words=line.split_ascii_whitespace();
        let Some(kind)=words.next()else{continue};
        match kind{
            "#"=>continue,
            "v"=>{
                let mut values=[0.0;3];
                for value in &mut values{*value=words.next().ok_or(INVALID)?.parse::<f64>().map_err(|_|INVALID)?;}
                if !values.iter().all(|v|v.is_finite())||words.next().is_some(){return Err(INVALID.into());}
                if positions.len()>=MAX_VERTICES{return Err("Trop de sommets OBJ.".into());}
                positions.try_reserve(1).map_err(|_|"Mémoire insuffisante.")?;
                positions.push(values);
            },
            "f"=>{
                let mut face=Vec::new();
                for token in words{
                    if face.len()>=MAX_FACE_VERTICES{return Err("Face OBJ hors limites.".into());}
                    face.try_reserve(1).map_err(|_|"Mémoire insuffisante.")?;
                    face.push(vertex_index(token,positions.len())?);
                }
                if face.len()<3{return Err(INVALID.into());}
                let needed=face.len()-2;
                if needed>MAX_TRIANGLES.saturating_sub(triangles.len()){return Err("Trop de triangles OBJ.".into());}
                triangles.try_reserve(needed).map_err(|_|"Mémoire insuffisante.")?;
                // Preserve listed winding. Fan triangulation is a display
                // convenience, not a claim that non-planar polygons are valid.
                for i in 1..face.len()-1{triangles.push([face[0],face[i],face[i+1]]);}
            },
            // Metadata and external references do not affect this preview.
            "vt"|"vn"|"o"|"g"|"s"|"usemtl"|"mtllib"=>{},
            _=>{},
        }
    }
    Mesh::new(positions,triangles)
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
    #[test]fn rejects_bad_indices_nonfinite_and_limits(){
        for input in [b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 0 2 3".as_slice(),b"v NaN 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3",b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 4"]{assert!(parse(input).is_err());}
        assert!(parse(b"v 0 0 0\nv 1 0 0\nv 0 1 0").is_err());
    }
}
