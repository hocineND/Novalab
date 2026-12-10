//! Geometry-only STL adapter; bounded streaming over verified in-memory bytes.
use super::{Mesh,MAX_SOURCE_BYTES,MAX_VERTICES,MAX_TRIANGLES};
use std::{collections::HashMap,io::Cursor};

pub(super) fn parse(bytes:&[u8])->Result<Mesh,String>{
    if bytes.is_empty()||bytes.len() as u64>MAX_SOURCE_BYTES{return Err("STL hors limites.".into());}
    // Exact binary length wins even when the header begins with "solid".
    let binary=bytes.get(80..84).and_then(|b|<[u8;4]>::try_from(b).ok()).map(u32::from_le_bytes)
        .filter(|&n|84+50*u64::from(n)==bytes.len() as u64);
    if let Some(count)=binary{
        if count==0||count as usize>MAX_TRIANGLES{return Err("Nombre de triangles hors limites.".into());}
    }else{
        // Limit individual ASCII lines before the library allocates strings.
        if !bytes.starts_with(b"solid")||bytes.split(|&b|b==b'\n').any(|line|line.len()>4096||!line.is_ascii()){
            return Err("En-tête STL invalide ou texte hors limites.".into());
        }
        let last=bytes.rsplit(|&b|b==b'\n').filter_map(|line|std::str::from_utf8(line).ok()).map(str::trim).find(|line|!line.is_empty());
        if !last.is_some_and(|line|line.split_ascii_whitespace().next()==Some("endsolid")){return Err("Fin STL absente.".into());}
    }
    let mut cursor=Cursor::new(bytes);
    let reader=stl_io::create_stl_reader(&mut cursor).map_err(|_|"STL illisible.")?;
    let mut vertices=Vec::<[f64;3]>::new();
    let mut triangles=Vec::<[u32;3]>::new();
    let mut index=HashMap::<[u32;3],u32>::new();
    for triangle in reader{
        if triangles.len()>=MAX_TRIANGLES{return Err("Trop de triangles.".into());}
        let triangle=triangle.map_err(|_|"Triangle STL incomplet.")?;
        let mut face=[0u32;3];
        for (i,p) in triangle.vertices.iter().enumerate(){
            let xyz=[p[0],p[1],p[2]];
            if xyz.iter().any(|v|!v.is_finite()){return Err("Coordonnée STL non finie.".into());}
            // Exact coordinate identity only; no tolerance welding.
            let key=xyz.map(|v|if v==0.{0}else{v.to_bits()});
            let id=if let Some(&id)=index.get(&key){id}else{
                if vertices.len()>=MAX_VERTICES{return Err("Trop de sommets.".into());}
                let id=vertices.len() as u32;
                vertices.try_reserve(1).map_err(|_|"Mémoire insuffisante.")?;
                index.try_reserve(1).map_err(|_|"Mémoire insuffisante.")?;
                vertices.push(xyz.map(f64::from));index.insert(key,id);id
            };
            face[i]=id;
        }
        // Retain original triangle order, including winding. Do not repair surfaces.
        triangles.try_reserve(1).map_err(|_|"Mémoire insuffisante.")?;
        triangles.push(face);
    }
    if binary.is_some_and(|count|count as usize!=triangles.len()){return Err("Nombre de triangles incohérent.".into());}
    Mesh::new(vertices,triangles)
}
#[cfg(test)]
mod tests{
    use super::*;
    const ASCII:&[u8]=b"solid fixture\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid fixture\n";
    fn binary()->Vec<u8>{
        let mut b=vec![0;80];b[..6].copy_from_slice(b"solid ");
        b.extend_from_slice(&1u32.to_le_bytes());
        for v in [0f32,0.,1.,0.,0.,0.,1.,0.,0.,0.,1.,0.]{b.extend_from_slice(&v.to_le_bytes());}
        b.extend_from_slice(&0u16.to_le_bytes());b
    }
    #[test]fn ascii_binary_same_geometry(){
        let a=parse(ASCII).unwrap();let b=parse(&binary()).unwrap();
        assert_eq!(a.positions(),b.positions());assert_eq!(a.triangles(),b.triangles());
        assert_eq!(a.triangles().len(),1);
    }
    #[test]fn rejects_bad_input(){
        let mut b=binary();b.pop();assert!(parse(&b).is_err());
        let mut b=binary();b[84+12..84+16].copy_from_slice(&f32::NAN.to_le_bytes());assert!(parse(&b).is_err());
        assert!(parse(&ASCII[..ASCII.len()-18]).is_err());
        assert!(parse(b"MZ").is_err());
        let mut b=vec![0;84];b[80..84].copy_from_slice(&u32::MAX.to_le_bytes());assert!(parse(&b).is_err());
    }
}
