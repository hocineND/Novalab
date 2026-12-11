//! Read-only, bounded assembly of explicitly selected models from one case.
//! Keep raw source coordinates in a shared frame. No inferred registration,
//! scaling or independent normalization of members.
use super::{Mesh,MAX_VERTICES,MAX_TRIANGLES,MAX_CURVE_SEGMENTS};
pub(crate) const MAX_MODELS:usize=8;
const PALETTE:[[u8;3];8]=[[222,212,189],[154,181,203],[235,190,124],[177,197,158],[183,162,210],[210,160,169],[131,190,185],[207,207,207]];
#[derive(Debug,Clone,Copy)]
pub(crate) struct MemberRange{pub first:u32,pub end:u32,pub curve_first:u32,pub curve_end:u32,pub center:[f64;3]}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
pub(crate) enum Tint{#[default] Original,Ivory,Blue,Gold,Green,Violet,Pink}
impl Tint{
    pub(crate) const ALL:[Self;7]=[Self::Original,Self::Ivory,Self::Blue,Self::Gold,Self::Green,Self::Violet,Self::Pink];
    pub(crate) fn rgb(self)->Option<[f32;3]>{
        let rgb=match self{Self::Original=>return None,Self::Ivory=>PALETTE[0],Self::Blue=>PALETTE[1],Self::Gold=>PALETTE[2],Self::Green=>PALETTE[3],Self::Violet=>PALETTE[4],Self::Pink=>PALETTE[5]};
        Some(rgb.map(|v|v as f32/255.0))
    }
}
impl std::fmt::Display for Tint{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(match self{Self::Original=>"Origine",Self::Ivory=>"Ivoire",Self::Blue=>"Bleu",Self::Gold=>"Ocre",Self::Green=>"Vert",Self::Violet=>"Violet",Self::Pink=>"Rose"})}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(crate) struct ModelStyle{pub visible:bool,pub opacity:u8,pub tint:Tint}
impl Default for ModelStyle{fn default()->Self{Self{visible:true,opacity:100,tint:Tint::Original}}}
impl ModelStyle{
    pub(crate) fn uniform(self)->[f32;4]{
        let [r,g,b]=self.tint.rgb().unwrap_or([-1.0;3]);
        [r,g,b,if self.visible{self.opacity.min(100) as f32/100.0}else{0.0}]
    }
}
pub(crate) fn isolate(styles:&mut [ModelStyle],index:usize){
    if index>=styles.len(){return;}
    for (i,s) in styles.iter_mut().enumerate(){s.visible=i==index;}
    if styles[index].opacity==0{styles[index].opacity=100;}
}
#[derive(Default)]
pub(crate) struct Assembly{
    positions:Vec<[f64;3]>,
    triangles:Vec<[u32;3]>,
    curves:Vec<[u32;2]>,
    curve_warning:bool,
    control_polygon:bool,
    texture_warning:bool,
    colors:Vec<[u8;3]>,
    models:usize,
    members:Vec<MemberRange>,
}
impl Assembly{
    pub(crate) fn push(&mut self,mesh:&Mesh)->Result<(),String>{
        if self.models>=MAX_MODELS||self.positions.len().saturating_add(mesh.positions().len())>MAX_VERTICES||
            self.triangles.len().saturating_add(mesh.triangles().len())>MAX_TRIANGLES||
            self.curves.len().saturating_add(mesh.curves().len())>MAX_CURVE_SEGMENTS{
            return Err("Scène trop volumineuse. Réduisez le nombre de modèles.".into());
        }
        let base=self.positions.len() as u32;
        let tint=PALETTE[self.models];
        self.positions.extend_from_slice(mesh.positions());
        let first=(self.triangles.len()*3) as u32;
        self.triangles.extend(mesh.triangles().iter().map(|t|t.map(|i|i+base)));
        let curve_first=(self.curves.len()*2) as u32;
        self.curves.extend(mesh.curves().iter().map(|e|e.map(|i|i+base)));
        self.members.push(MemberRange{first,end:(self.triangles.len()*3) as u32,curve_first,curve_end:(self.curves.len()*2) as u32,center:mesh.bounds().center()});
        if let Some(colors)=mesh.colors(){self.colors.extend_from_slice(colors);}
        else{self.colors.extend(std::iter::repeat(tint).take(mesh.positions().len()));}
        self.curve_warning|=mesh.curve_warning;
        self.control_polygon|=mesh.control_polygon;
        self.texture_warning|=mesh.texture_warning||mesh.embedded_texture().is_some();
        self.models+=1;Ok(())
    }
    pub(crate) fn finish(self)->Result<Mesh,String>{
        if self.models<2{return Err("Sélectionnez au moins deux modèles.".into());}
        let mut mesh=Mesh::new(self.positions,self.triangles)?.with_colors(self.colors)?.with_curves(self.curves)?;
        mesh.members=self.members;mesh.curve_warning=self.curve_warning;mesh.control_polygon=self.control_polygon;mesh.texture_warning=self.texture_warning;Ok(mesh)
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
        assert_eq!((m.members[0].first,m.members[0].end),(0,3));
        assert_eq!((m.members[1].first,m.members[1].end),(3,6));
    }
    #[test]fn curves_keep_member_ranges_and_shared_coordinates(){
        let a=triangle(10.).with_curves(vec![[0,1]]).unwrap();
        let b=triangle(20.).with_curves(vec![[1,2]]).unwrap();
        let mut assembly=Assembly::default();assembly.push(&a).unwrap();assembly.push(&b).unwrap();
        let m=assembly.finish().unwrap();
        assert_eq!(m.curves(),&[[0,1],[4,5]]);
        assert_eq!((m.members[1].curve_first,m.members[1].curve_end),(2,4));
    }
    #[test]fn live_styles_do_not_change_source_geometry(){
        let mut styles=vec![ModelStyle::default();3];
        styles[1].opacity=35;styles[1].tint=Tint::Blue;isolate(&mut styles,1);
        assert_eq!(styles[0].uniform()[3],0.0);assert_eq!(styles[1].uniform()[3],0.35);
        assert!(styles[1].uniform()[0]>=0.0);assert!(!styles[2].visible);
        for style in &mut styles{style.visible=true;}
        assert_eq!(styles[1].opacity,35);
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
