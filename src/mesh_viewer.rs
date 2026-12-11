//! Bounded, read-only geometry foundation for the native Iced/wgpu viewer.
//! No GPU context, parser allocation, or background task until requested.
use sha2::{Digest,Sha256};
mod stl;
mod ply;
mod obj;
mod spline;
mod dcm;
pub(crate) mod gpu;
pub(crate) mod scene;
pub(crate) mod section;
pub(crate) mod contour;
pub(crate) mod inspection;
pub(crate) mod integrity;
pub(crate) mod toolbar;
pub(crate) mod texture;
pub(crate) mod measurement;
pub(crate) mod orientation_cube;
pub(crate) mod shell_preview;
pub fn parse(source:&Source)->Result<Mesh,String>{match source.format{Format::Stl=>stl::parse(source.bytes()),Format::Ply=>ply::parse(source.bytes()),Format::Obj=>obj::parse(source.bytes()),Format::Dcm=>dcm::parse(source.bytes())}}
use std::sync::Arc;
pub const MAX_SOURCE_BYTES:u64=128*1024*1024;
pub const MAX_VERTICES:usize=2_000_000;
pub const MAX_TRIANGLES:usize=2_000_000;
pub(crate) const MAX_CURVE_SEGMENTS:usize=100_000;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Format{Stl,Ply,Obj,Dcm}
impl Format{
    pub fn from_name(name:&str)->Option<Self>{
        match std::path::Path::new(name).extension()?.to_str()?.to_ascii_lowercase().as_str(){
            "stl"=>Some(Self::Stl),"ply"=>Some(Self::Ply),"obj"=>Some(Self::Obj),"dcm"=>Some(Self::Dcm),_=>None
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
    /// Local utility input has no registry digest to compare against. It is
    /// hashed and bounded, but never represented as a verified dossier asset.
    pub(crate) fn read_local(path:&std::path::Path,remaining:u64)->Result<Self,String>{
        let limit=remaining.min(MAX_SOURCE_BYTES);
        use std::io::Read;
        let format=Format::from_name(path.to_str().ok_or("Nom de fichier invalide.")?)
            .ok_or("Format non pris en charge (STL, PLY, OBJ, DCM dentaire).")?;
        let file=std::fs::File::open(path).map_err(|_|"Impossible d’ouvrir le modèle.")?;
        let metadata=file.metadata().map_err(|_|"Impossible de lire le modèle.")?;
        if !metadata.is_file()||metadata.len()==0||metadata.len()>limit{
            return Err("Modèle vide ou hors limites.".into());
        }
        let mut bytes=Vec::new();
        file.take(limit+1).read_to_end(&mut bytes).map_err(|_|"Lecture du modèle impossible.")?;
        if bytes.is_empty()||bytes.len() as u64>limit{return Err("Modèle vide ou hors limites.".into());}
        let digest=Sha256::digest(&bytes).into();
        Ok(Self{format,digest,bytes:bytes.into()})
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
    curves:Vec<[u32;2]>,
    uv:Option<Vec<[[f32;2];3]>>,
    pub(crate) curve_warning:bool,
    pub(crate) control_polygon:bool,
    pub(crate) texture_warning:bool,
    embedded_texture:Option<Arc<texture::Image>>,
    pub(crate) members:Vec<scene::MemberRange>,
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
        Ok(Self{positions,triangles,bounds,colors:None,curves:Vec::new(),uv:None,curve_warning:false,control_polygon:false,texture_warning:false,embedded_texture:None,members:Vec::new()})
    }
    pub fn with_colors(mut self,colors:Vec<[u8;3]>)->Result<Self,String>{if colors.len()!=self.positions.len(){return Err("Couleurs de sommet incohérentes.".into());}self.colors=Some(colors);Ok(self)}
    pub(crate) fn with_curves(mut self,curves:Vec<[u32;2]>)->Result<Self,String>{
        if curves.len()>MAX_CURVE_SEGMENTS||curves.iter().any(|e|e[0]==e[1]||e.iter().any(|&i|i as usize>=self.positions.len())){
            return Err("Segments de courbe invalides ou hors limites.".into());
        }
        self.curves=curves;Ok(self)
    }
    pub(crate) fn with_uv(mut self,uv:Vec<[[f32;2];3]>)->Result<Self,String>{
        if uv.len()!=self.triangles.len()||uv.len()>texture::MAX_TEXTURE_TRIANGLES||
            uv.iter().flatten().flatten().any(|v|!v.is_finite()||v.abs()>1000.0){
            return Err("Coordonnées de texture invalides ou hors limites.".into());
        }
        self.uv=Some(uv);Ok(self)
    }
    pub(crate) fn with_embedded_texture(mut self,image:texture::Image)->Self{
        if self.uv.is_some(){self.embedded_texture=Some(Arc::new(image));}else{self.texture_warning=true;}
        self
    }
    pub(crate) fn embedded_texture(&self)->Option<Arc<texture::Image>>{self.embedded_texture.clone()}
    pub(crate) fn uv(&self)->Option<&[[[f32;2];3]]>{self.uv.as_deref()}
    pub(crate) fn curves(&self)->&[[u32;2]]{&self.curves}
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
/// A fixed-size software view for the existing native image panel. Sampling
/// limits work for very dense scans without changing the source geometry.
pub fn render_preview(mesh:&Mesh,yaw:f32,pitch:f32,zoom:f32,pan:[f32;2])->(u32,u32,Vec<u8>){
    const W:usize=512;const H:usize=384;const MAX_EDGES:usize=30_000;
    let mut rgba=vec![0u8;W*H*4];
    for pixel in rgba.chunks_exact_mut(4){pixel.copy_from_slice(&[26,34,45,255]);}
    let project=|p:[f64;3]|{
        let [x,y,z]=mesh.display_position(p);
        let u=x*yaw.cos()-z*yaw.sin();
        let depth=x*yaw.sin()+z*yaw.cos();
        let v=y*pitch.cos()-depth*pitch.sin();
        (((u*0.78*zoom+0.5+pan[0])*(W-1) as f32) as i32,((0.5-v*0.78*zoom+pan[1])*(H-1) as f32) as i32)
    };
    let stride=(mesh.triangles.len().saturating_mul(3).saturating_add(MAX_EDGES-1)/MAX_EDGES).max(1);
    for face in mesh.triangles.iter().step_by(stride){
        let points=face.map(|i|project(mesh.positions[i as usize]));
        for edge in 0..3{
            let (mut x,mut y)=points[edge];let (tx,ty)=points[(edge+1)%3];
            let dx=(tx-x).abs();let dy=-(ty-y).abs();let sx=if x<tx{1}else{-1};let sy=if y<ty{1}else{-1};let mut error=dx+dy;
            loop{
                if (0..W as i32).contains(&x)&&(0..H as i32).contains(&y){let at=(y as usize*W+x as usize)*4;rgba[at..at+4].copy_from_slice(&[135,196,211,255]);}
                if x==tx&&y==ty{break;}
                let twice=2*error;if twice>=dy{error+=dy;x+=sx;}if twice<=dx{error+=dx;y+=sy;}
            }
        }
    }
    (W as u32,H as u32,rgba)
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
