//! Bounded, read-only geometry foundation for the native Iced/wgpu viewer.
//! No GPU context, parser allocation, or background task until requested.
use sha2::{Digest,Sha256};
mod stl;
mod ply;
pub fn parse(source:&Source)->Result<Mesh,String>{match source.format{Format::Stl=>stl::parse(source.bytes()),Format::Ply=>ply::parse(source.bytes()),_=>Err("Analyse de ce format pas encore disponible.".into())}}
use std::sync::Arc;
pub const MAX_SOURCE_BYTES:u64=128*1024*1024;
pub const MAX_VERTICES:usize=2_000_000;
pub const MAX_TRIANGLES:usize=2_000_000;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Format{Stl,Ply,Obj}
impl Format{
    pub fn from_name(name:&str)->Option<Self>{
        match std::path::Path::new(name).extension()?.to_str()?.to_ascii_lowercase().as_str(){
            "stl"=>Some(Self::Stl),"ply"=>Some(Self::Ply),"obj"=>Some(Self::Obj),_=>None
        }
    }
}
/// Verified bytes remain separate from mutable camera/display settings.
/// No external dependencies or references are resolved by the viewer.
#[derive(Debug,Clone)]
pub struct Source{
    pub format:Format,
    pub digest:[u8;32],
    bytes:Arc<[u8]>,
}
impl Source{
    pub fn verify(format:Format,bytes:Vec<u8>,expected:&str)->Result<Self,String>{
        if bytes.is_empty()||bytes.len() as u64>MAX_SOURCE_BYTES{return Err("Modèle vide ou hors limites.".into());}
        let hash=Sha256::digest(&bytes);
        if format!("{hash:x}")!=expected{return Err("Intégrité du modèle non confirmée.".into());}
        Ok(Self{format,digest:hash.into(),bytes:bytes.into()})
    }
    pub fn bytes(&self)->&[u8]{&self.bytes}
}
/// Source coordinates are retained as f64. GPU coordinates are derived and
/// normalized separately, never used to infer physical measurements.
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Bounds{pub min:[f64;3],pub max:[f64;3]}
impl Bounds{
    pub fn center(self)->[f64;3]{std::array::from_fn(|i|self.min[i]*0.5+self.max[i]*0.5)}
    pub fn span(self)->f64{(0..3).map(|i|self.max[i]-self.min[i]).fold(0.,f64::max)}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Units{Unknown,Millimetres}
#[derive(Debug)]
pub struct Mesh{
    positions:Vec<[f64;3]>,
    triangles:Vec<[u32;3]>,
    bounds:Bounds,
    colors:Option<Vec<[u8;3]>>,
}
impl Mesh{
    pub fn new(positions:Vec<[f64;3]>,triangles:Vec<[u32;3]>)->Result<Self,String>{
        if positions.is_empty()||positions.len()>MAX_VERTICES||triangles.is_empty()||triangles.len()>MAX_TRIANGLES{return Err("Complexité du maillage hors limites.".into());}
        let mut min=[f64::INFINITY;3];let mut max=[f64::NEG_INFINITY;3];
        for p in &positions{for i in 0..3{
            if !p[i].is_finite(){return Err("Coordonnée non finie.".into());}
            min[i]=min[i].min(p[i]);max[i]=max[i].max(p[i]);
        }}
        let bounds=Bounds{min,max};
        if !bounds.span().is_finite()||bounds.span()<=0.{return Err("Dimensions du modèle invalides.".into());}
        for t in &triangles{
            if t.iter().any(|&i|i as usize>=positions.len())||t[0]==t[1]||t[1]==t[2]||t[0]==t[2]{return Err("Indice de triangle invalide.".into());}
        }
        Ok(Self{positions,triangles,bounds,colors:None})
    }
    pub fn with_colors(mut self,colors:Vec<[u8;3]>)->Result<Self,String>{if colors.len()!=self.positions.len(){return Err("Couleurs de sommet incohérentes.".into());}self.colors=Some(colors);Ok(self)}
    pub fn colors(&self)->Option<&[[u8;3]]>{self.colors.as_deref()}
    pub fn positions(&self)->&[[f64;3]]{&self.positions}
    pub fn triangles(&self)->&[[u32;3]]{&self.triangles}
    pub fn bounds(&self)->Bounds{self.bounds}
    pub fn units(&self)->Units{Units::Unknown}
    /// Display only: normalized coordinates keep GPU floats well conditioned.
    pub fn display_position(&self,p:[f64;3])->[f32;3]{
        let center=self.bounds.center();let span=self.bounds.span();
        std::array::from_fn(|i|((p[i]-center[i])/span) as f32)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn validates_geometry_and_preserves_source(){
        let positions=vec![[100.,200.,300.],[102.,200.,300.],[100.,202.,300.]];
        let mesh=Mesh::new(positions.clone(),vec![[0,1,2]]).unwrap();
        assert_eq!(mesh.positions(),positions.as_slice());
        assert_eq!(mesh.units(),Units::Unknown);
        assert_eq!(mesh.display_position(positions[0]),[-0.5,-0.5,0.]);
        assert!(Mesh::new(positions.clone(),vec![[0,1,3]]).is_err());
        assert!(Mesh::new(vec![[f64::NAN,0.,0.]],vec![[0,1,2]]).is_err());
    }
    #[test]fn source_digest_and_format(){
        let bytes=b"synthetic mesh".to_vec();let hash=format!("{:x}",Sha256::digest(&bytes));
        assert!(Source::verify(Format::Stl,bytes.clone(),&hash).is_ok());
        assert!(Source::verify(Format::Stl,bytes,"bad").is_err());
        assert_eq!(Format::from_name("scan.PLY"),Some(Format::Ply));
        assert_eq!(Format::from_name("scan.blend"),None);
    }
}
