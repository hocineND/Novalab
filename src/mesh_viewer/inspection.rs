//! Small optional visual guides; independent of source geometry and database.
use iced::{Alignment,Element};
use iced::widget::{checkbox,column,pick_list,row,text};
use super::Mesh;

#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
pub(crate) enum Rotation{#[default] Free,Horizontal,Vertical}
impl Rotation{
    const ALL:[Self;3]=[Self::Free,Self::Horizontal,Self::Vertical];
    pub(crate) fn restrict(self,dx:f32,dy:f32,pan:bool)->(f32,f32){
        if pan{return (dx,dy);}
        match self{Self::Free=>(dx,dy),Self::Horizontal=>(dx,0.),Self::Vertical=>(0.,dy)}
    }
}
impl std::fmt::Display for Rotation{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{
        f.write_str(match self{Self::Free=>"Rotation libre",Self::Horizontal=>"Rotation horizontale",Self::Vertical=>"Rotation verticale"})
    }
}
#[derive(Debug,Clone,Copy)]
pub(crate) struct Options{pub bounds:bool,pub axes:bool,pub backfaces:bool,pub rotation:Rotation}
impl Default for Options{
    fn default()->Self{Self{bounds:false,axes:false,backfaces:true,rotation:Rotation::Free}}
}
#[derive(Debug,Clone,Copy)]
pub(crate) enum Event{Bounds(bool),Axes(bool),Backfaces(bool),Rotation(Rotation)}
impl Options{
    pub(crate) fn update(&mut self,event:Event){
        match event{Event::Bounds(v)=>self.bounds=v,Event::Axes(v)=>self.axes=v,Event::Backfaces(v)=>self.backfaces=v,Event::Rotation(v)=>self.rotation=v}
    }
}
pub(crate) fn controls(options:Options,wireframe:bool)->Element<'static,Event>{
    let mut bar=row![
        checkbox(options.bounds).label("Boîte englobante").on_toggle(Event::Bounds),
        checkbox(options.axes).label("Axes XYZ").on_toggle(Event::Axes)
    ].spacing(8).align_y(Alignment::Center);
    if !wireframe{bar=bar.push(checkbox(options.backfaces).label("Faces arrière").on_toggle(Event::Backfaces));}
    let mut panel=column![bar,pick_list(Rotation::ALL.to_vec(),Some(options.rotation),Event::Rotation)].spacing(4);
    if options.axes{panel=panel.push(text("X rouge · Y vert · Z bleu · centre de la boîte").size(12));}
    panel.into()
}
pub(crate) const BOX_VERTICES:u32=24;
pub(crate) const GUIDE_VERTICES:u32=30;
/// 12 AABB edges followed by three positive coordinate axes at the bounding-box
/// center. Lines are an explicit on-top overlay, not mesh edges or file origin.
pub(crate) fn vertices(mesh:&Mesh)->Vec<u8>{
    let b=mesh.bounds();
    let lo=mesh.display_position(b.min);
    let hi=mesh.display_position(b.max);
    let corners:[[f32;3];8]=std::array::from_fn(|i|std::array::from_fn(|a|if i&(1<<a)==0{lo[a]}else{hi[a]}));
    let mut bytes=Vec::with_capacity(GUIDE_VERTICES as usize*28);
    let mut vertex=|p:[f32;3],color:[u8;4]|{
        for v in p.into_iter().chain([0.0f32;3]){bytes.extend_from_slice(&v.to_ne_bytes());}
        bytes.extend_from_slice(&color);
    };
    for i in 0..8{for axis in 0..3{
        if i&(1<<axis)==0{
            vertex(corners[i],[155,181,203,255]);vertex(corners[i|(1<<axis)],[155,181,203,255]);
        }
    }}
    let colors=[[245,90,90,255],[86,220,130,255],[85,160,255,255]];
    for axis in 0..3{
        let mut end=[0.;3];end[axis]=0.58;
        vertex([0.;3],colors[axis]);vertex(end,colors[axis]);
    }
    bytes
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn guides_use_fixed_small_buffer_and_source_bounds(){
        let m=Mesh::new(vec![[-2.,0.,0.],[2.,0.,0.],[0.,2.,1.]],vec![[0,1,2]]).unwrap();
        let data=vertices(&m);
        assert_eq!(data.len(),GUIDE_VERTICES as usize*28);
        let x=f32::from_ne_bytes(data[0..4].try_into().unwrap());
        let y=f32::from_ne_bytes(data[4..8].try_into().unwrap());
        assert_eq!((x,y),(-0.5,-0.25));
        assert_eq!(&data[24*28+24..24*28+28],&[245,90,90,255]);
    }
    #[test]fn locking_orbit_does_not_lock_pan(){
        assert_eq!(Rotation::Horizontal.restrict(3.,4.,false),(3.,0.));
        assert_eq!(Rotation::Vertical.restrict(3.,4.,false),(0.,4.));
        assert_eq!(Rotation::Vertical.restrict(3.,4.,true),(3.,4.));
        assert!(Options::default().backfaces);
    }
}
