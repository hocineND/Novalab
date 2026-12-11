//! Read-only, bounded assembly of explicitly selected models from one case.
//! Keep raw source coordinates in a shared frame. No inferred registration,
//! scaling or independent normalization of members.
use super::{Mesh,MAX_VERTICES,MAX_TRIANGLES};
pub(crate) const MAX_MODELS:usize=8;
const PALETTE:[[u8;3];8]=[[222,212,189],[154,181,203],[235,190,124],[177,197,158],[183,162,210],[210,160,169],[131,190,185],[207,207,207]];
#[derive(Default)]
pub(crate) struct Assembly{
    positions:Vec<[f64;3]>,
    triangles:Vec<[u32;3]>,
    colors:Vec<[u8;3]>,
    models:usize,
}
impl Assembly{
    pub(crate) fn push(&mut self,mesh:&Mesh)->Result<(),String>{
        if self.models>=MAX_MODELS||self.positions.len().saturating_add(mesh.positions().len())>MAX_VERTICES||
            self.triangles.len().saturating_add(mesh.triangles().len())>MAX_TRIANGLES{
            return Err("Scène trop volumineuse. Réduisez le nombre de modèles.".into());
        }
        let base=self.positions.len() as u32;
        let tint=PALETTE[self.models];
        self.positions.extend_from_slice(mesh.positions());
        self.triangles.extend(mesh.triangles().iter().map(|t|t.map(|i|i+base)));
        if let Some(colors)=mesh.colors(){self.colors.extend_from_slice(colors);}
        else{self.colors.extend(std::iter::repeat(tint).take(mesh.positions().len()));}
        self.models+=1;Ok(())
    }
    pub(crate) fn finish(self)->Result<Mesh,String>{
        if self.models<2{return Err("Sélectionnez au moins deux modèles.".into());}
        Mesh::new(self.positions,self.triangles)?.with_colors(self.colors)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn triangle(x:f64)->Mesh{
        Mesh::new(vec![[x,0.,0.],[x+1.,0.,0.],[x,1.,0.]],vec![[0,1,2]]).unwrap()
    }
    #[test]fn preserves_shared_coordinates_and_indices(){
        let mut a=Assembly::default();a.push(&triangle(10.)).unwrap();a.push(&triangle(20.)).unwrap();
        let m=a.finish().unwrap();
        assert_eq!(m.positions()[0],[10.,0.,0.]);assert_eq!(m.positions()[3],[20.,0.,0.]);
        assert_eq!(m.triangles(),&[[0,1,2],[3,4,5]]);
        assert_eq!(m.bounds().min,[10.,0.,0.]);assert_eq!(m.bounds().max,[21.,1.,0.]);
        assert_ne!(m.colors().unwrap()[0],m.colors().unwrap()[3]);
    }
    #[test]fn preserves_rgb_and_enforces_member_limit(){
        let mut a=Assembly::default();
        let m=triangle(0.).with_colors(vec![[11,22,33];3]).unwrap();
        for _ in 0..MAX_MODELS{a.push(&m).unwrap();}
        assert!(a.push(&m).is_err());
        assert_eq!(a.finish().unwrap().colors().unwrap()[0],[11,22,33]);
        assert!(Assembly::default().finish().is_err());
    }
}
