//! One non-destructive clipping plane in normalized source coordinates.
//! Fragment clipping adapted from Polyscope-rs (MIT; see THIRD_PARTY_POLYSCOPE.md).
use iced::{Element,Length,Alignment};
use iced::widget::{pick_list,row,slider,text};

#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
pub(crate) enum Axis{#[default] Off,X,Y,Z}
impl Axis{
    const ALL:[Self;4]=[Self::Off,Self::X,Self::Y,Self::Z];
    fn normal(self)->[f32;3]{
        match self{Self::Off=>[0.;3],Self::X=>[1.,0.,0.],Self::Y=>[0.,1.,0.],Self::Z=>[0.,0.,1.]}
    }
}
impl std::fmt::Display for Axis{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{
        f.write_str(match self{Self::Off=>"Sans coupe",Self::X=>"Axe X",Self::Y=>"Axe Y",Self::Z=>"Axe Z"})
    }
}
#[derive(Debug,Clone,Copy,Default,PartialEq,Eq)]
pub(crate) struct Section{axis:Axis,offset:i32,flipped:bool,contour:bool}
#[derive(Debug,Clone,Copy)]
pub(crate) enum Event{Axis(Axis),Offset(i32),Flip,Contour,Reset}
impl Section{
    pub(crate) fn active(self)->bool{self.axis!=Axis::Off}
    pub(crate) fn contour_active(self)->bool{self.active()&&self.contour}
    pub(crate) fn plane(self)->Option<(usize,i32)>{
        Some((match self.axis{Axis::Off=>return None,Axis::X=>0,Axis::Y=>1,Axis::Z=>2},self.offset))
    }
    pub(crate) fn toggle_event(self)->Event{if self.active(){Event::Reset}else{Event::Axis(Axis::Z)}}
    pub(crate) fn update(&mut self,event:Event){
        match event{
            Event::Axis(axis)=>{if self.axis!=axis{self.contour=false;}self.axis=axis;},
            Event::Offset(value)=>{let value=value.clamp(-100,100);if self.offset!=value{self.contour=false;}self.offset=value;},
            Event::Flip=>self.flipped=!self.flipped,
            Event::Contour=>{if self.active(){self.contour=!self.contour;}},
            Event::Reset=>*self=Self::default(),
        }
    }
    /// Plane equation dot(p, normal) - offset >= 0. Zero normal disables
    /// clipping; offset spans the entire normalized bounding box, including edges.
    pub(crate) fn uniform(self)->[f32;4]{
        if self.axis==Axis::Off{return [0.;4];}
        let n=self.axis.normal();
        let sign=if self.flipped{-1.}else{1.};
        [n[0]*sign,n[1]*sign,n[2]*sign,self.offset as f32*0.0051*sign]
    }
}
pub(crate) fn controls(section:Section,dark:bool)->Element<'static,Event>{
    let mut bar=row![text("Coupe"),pick_list(Axis::ALL.to_vec(),Some(section.axis),Event::Axis)]
        .spacing(8).align_y(Alignment::Center);
    if section.axis!=Axis::Off{
        bar=bar.push(slider(-100..=100,section.offset,Event::Offset).width(Length::Fill))
            .push(super::toolbar::setting("mesh_backfaces","Inverser","Inverser",dark,section.flipped,true,Event::Flip))
            .push(super::toolbar::setting("mesh_section","Coupe 2D",if section.contour_active(){"Fermer 2D"}else{"Calculer coupe 2D"},dark,section.contour_active(),true,Event::Contour))
            .push(super::toolbar::setting("refresh","Réinitialiser","Réinitialiser",dark,false,true,Event::Reset));
    }
    bar.into()
}
#[cfg(test)]
mod tests{
    use super::*;
    fn kept(s:Section,p:[f32;3])->bool{
        let [x,y,z,d]=s.uniform();
        p[0]*x+p[1]*y+p[2]*z-d>=0.
    }
    #[test]fn off_keeps_all_and_flip_keeps_opposite_half(){
        let mut s=Section::default();
        assert!(kept(s,[-0.5,-0.5,-0.5]));
        s.update(Event::Axis(Axis::X));
        assert!(kept(s,[0.25,0.,0.]));
        assert!(!kept(s,[-0.25,0.,0.]));
        s.update(Event::Flip);
        assert!(!kept(s,[0.25,0.,0.]));
        assert!(kept(s,[-0.25,0.,0.]));
    }
    #[test]fn contour_is_explicit_and_plane_motion_invalidates_it(){
        let mut s=Section::default();s.update(Event::Contour);assert!(!s.contour_active());
        s.update(Event::Axis(Axis::Z));s.update(Event::Contour);assert!(s.contour_active());
        s.update(Event::Flip);assert!(s.contour_active());
        s.update(Event::Offset(10));assert!(!s.contour_active());assert_eq!(s.plane(),Some((2,10)));
        s.update(Event::Contour);s.update(Event::Axis(Axis::X));assert!(!s.contour_active());
    }
    #[test]fn offset_is_bounded_and_reset_disables(){
        let mut s=Section::default();
        s.update(Event::Axis(Axis::Z));
        s.update(Event::Offset(999));
        assert_eq!(s.offset,100);
        assert!(!kept(s,[0.,0.,0.5]));
        s.update(Event::Offset(-999));
        assert!(kept(s,[0.,0.,-0.5]));
        s.update(Event::Reset);
        assert_eq!(s.uniform(),[0.;4]);
    }
}
