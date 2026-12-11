//! Read-only two-point inspection of a single solid mesh.
//! CPU ray/triangle intersection matches the current native shader projection;
//! no GPU readback, per-frame search, geometry duplication or inferred units.
use iced::{Alignment,Element,Point,Rectangle};
use iced::widget::{checkbox,column,row,text};
use super::{Mesh,gpu::{Camera,Projection},section::Section};
type Vec3=[f64;3];
#[derive(Debug,Clone,Copy)]
pub(crate) struct Hit{source:Vec3,display:[f32;3]}
#[derive(Debug,Clone,Copy,Default)]
pub(crate) struct Measurement{
    pub enabled:bool,
    millimetres:bool,
    points:[Option<Hit>;2],
    missed:bool,
}
#[derive(Debug,Clone,Copy)]
pub(crate) enum Event{Toggle,Millimetres(bool),Clear}
impl Measurement{
    pub(crate) fn confirmed_mm(self)->bool{self.millimetres}
    pub(crate) fn update(&mut self,event:Event){
        match event{
            Event::Toggle=>{self.enabled=!self.enabled;self.clear();},
            Event::Millimetres(value)=>self.millimetres=value,
            Event::Clear=>self.clear(),
        }
    }
    pub(crate) fn clear(&mut self){self.points=[None,None];self.missed=false;}
    pub(crate) fn disable(&mut self){self.enabled=false;self.clear();}
    pub(crate) fn pick(&mut self,hit:Option<Hit>){
        if !self.enabled{return;}
        let Some(hit)=hit else{self.missed=true;return;};
        self.missed=false;
        if self.points[0].is_none()||self.points[1].is_some(){self.points=[Some(hit),None];}
        else{self.points[1]=Some(hit);}
    }
    fn distance(self)->Option<f64>{
        let [Some(a),Some(b)]=self.points else{return None;};
        let d=sub(a.source,b.source);
        let value=d[0].hypot(d[1]).hypot(d[2]);
        value.is_finite().then_some(value)
    }
    pub(crate) fn markers(self,zoom:f32)->[[f32;4];2]{
        if !self.enabled{return [[0.;4];2];}
        self.points.map(|p|p.map_or([0.;4],|h|[h.display[0],h.display[1],h.display[2],0.012/zoom.clamp(0.25,8.0)]))
    }
}
pub(crate) fn controls(m:Measurement,available:bool,dark:bool)->Element<'static,Event>{
    if !available{return text("Mesure : disponible sur un modèle unique en affichage solide.").size(12).into();}
    if !m.enabled{return iced::widget::Space::new().height(0).into();}
    let bar=row![checkbox(m.millimetres).label("Le fichier est en mm (confirmé)").on_toggle(Event::Millimetres),
        super::toolbar::setting("trash","Effacer les points","Effacer",dark,false,true,Event::Clear)].spacing(8).align_y(Alignment::Center);
    let label=if m.missed{"Aucune surface à cet endroit. Cliquez de nouveau.".to_owned()}
        else if let Some(d)=m.distance(){
            if m.millimetres{format!("A–B : {d:.2} mm · unités confirmées par l’utilisateur")}
            else{format!("A–B : {d:.3} unités du fichier · échelle inconnue")}
        }else if m.points[1].is_some(){"Distance hors limites.".into()}
        else if m.points[0].is_some(){"A sélectionné · cliquez sur B.".into()}
        else{"Cliquez sur A puis B avec la souris. Clic droit : rotation.".into()};
    column![bar,text(label).size(13),text("Distance indicative, non métrologique. Confirmer l’unité auprès de la source.").size(12)].spacing(4).into()
}
fn sub(a:Vec3,b:Vec3)->Vec3{std::array::from_fn(|i|a[i]-b[i])}
fn add(a:Vec3,b:Vec3)->Vec3{std::array::from_fn(|i|a[i]+b[i])}
fn mul(a:Vec3,k:f64)->Vec3{a.map(|x|x*k)}
fn dot(a:Vec3,b:Vec3)->f64{a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn cross(a:Vec3,b:Vec3)->Vec3{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn inverse_rotate(p:Vec3,c:Camera)->Vec3{
    let (sy,cy)=(c.yaw.sin() as f64,c.yaw.cos() as f64);
    let (sp,cp)=(c.pitch.sin() as f64,c.pitch.cos() as f64);
    let y=p[1]*cp+p[2]*sp;
    let d=-p[1]*sp+p[2]*cp;
    [p[0]*cy+d*sy,y,-p[0]*sy+d*cy]
}
/// Möller–Trumbore, two-sided. Return ray parameter and barycentric weights.
fn intersect(o:Vec3,d:Vec3,a:Vec3,b:Vec3,c:Vec3)->Option<(f64,f64,f64)>{
    let e1=sub(b,a);let e2=sub(c,a);let p=cross(d,e2);let det=dot(e1,p);
    if !det.is_finite()||det.abs()<1e-14{return None;}
    let inv=det.recip();let s=sub(o,a);let u=dot(s,p)*inv;
    if !(0.0..=1.0).contains(&u){return None;}
    let q=cross(s,e1);let v=dot(d,q)*inv;
    if v<0.||u+v>1.||!v.is_finite(){return None;}
    let t=dot(e2,q)*inv;
    (t.is_finite()&&(0.0..=2.0).contains(&t)).then_some((t,u,v))
}
/// Pick the frontmost unclipped triangle. Geometry search runs only on a
/// deliberate click, bounded by the existing two-million-triangle parser cap.
pub(crate) fn pick(mesh:&Mesh,camera:Camera,projection:Projection,section:Section,bounds:Rectangle,point:Point,backfaces:bool)->Option<Hit>{
    if !mesh.members.is_empty()||!bounds.contains(point)||bounds.width<1.||bounds.height<1.||
       !camera.zoom.is_finite()||camera.zoom<=0.||!camera.yaw.is_finite()||!camera.pitch.is_finite()||
       !camera.pan.iter().all(|v|v.is_finite()){return None;}
    let span=(bounds.width.min(bounds.height).max(1.)*1.5*camera.zoom) as f64;
    let x=2.*(point.x-bounds.x-bounds.width*0.5-camera.pan[0]*bounds.width) as f64/span;
    let y=-2.*(point.y-bounds.y-bounds.height*0.5-camera.pan[1]*bounds.height) as f64/span;
    let (o,d)=match projection{
        Projection::Orthographic=>([x,y,1.],[0.,0.,-1.]),
        Projection::Perspective=>([x*0.6,y*0.6,1.],[x*0.4,y*0.4,-1.]),
    };
    let o=inverse_rotate(o,camera);let d=inverse_rotate(d,camera);
    if !o.iter().chain(d.iter()).all(|v|v.is_finite()){return None;}
    let [nx,ny,nz,offset]=section.uniform().map(f64::from);
    let plane=[nx,ny,nz];
    let mut best=2.0;
    let mut result=None;
    for &[a,b,c] in mesh.triangles(){
        let raw=[mesh.positions()[a as usize],mesh.positions()[b as usize],mesh.positions()[c as usize]];
        let [p,q,r]=raw.map(|v|mesh.display_position(v).map(f64::from));
        if !backfaces&&dot(cross(sub(q,p),sub(r,p)),d)>=0.0{continue;}
        if let Some((t,u,v))=intersect(o,d,p,q,r){
            if t>=best{continue;}
            let normalized=add(p,add(mul(sub(q,p),u),mul(sub(r,p),v)));
            if dot(normalized,plane)<offset{continue;}
            let source=add(raw[0],add(mul(sub(raw[1],raw[0]),u),mul(sub(raw[2],raw[0]),v)));
            if !source.iter().all(|v|v.is_finite()){continue;}
            best=t;
            result=Some(Hit{source,display:normalized.map(|v|v as f32)});
        }
    }
    result
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::mesh_viewer::section::{Axis,Event as SectionEvent};
    fn camera()->Camera{Camera{yaw:0.,pitch:0.,zoom:1.,pan:[0.;2]}}
    fn bounds()->Rectangle{Rectangle{x:0.,y:0.,width:200.,height:200.}}
    fn mesh()->Mesh{
        Mesh::new(vec![[-10.,-10.,0.],[10.,-10.,0.],[0.,10.,0.],[-10.,-10.,5.],[10.,-10.,5.],[0.,10.,5.]],vec![[0,1,2],[3,4,5]]).unwrap()
    }
    #[test]fn nearest_surface_and_clipping(){
        let mesh=mesh();let point=Point::new(100.,100.);let mut section=Section::default();
        for projection in [Projection::Orthographic,Projection::Perspective]{
            let hit=pick(&mesh,camera(),projection,section,bounds(),point,true).unwrap();
            assert!((hit.source[2]-5.).abs()<1e-8);
        }
        section.update(SectionEvent::Axis(Axis::Z));section.update(SectionEvent::Flip);
        let hit=pick(&mesh,camera(),Projection::Orthographic,section,bounds(),point,true).unwrap();
        assert!(hit.source[2].abs()<1e-8);
        assert!(pick(&mesh,camera(),Projection::Orthographic,section,bounds(),Point::new(0.,0.),true).is_none());
    }
    #[test]fn hidden_backfaces_are_not_picked(){
        let mesh=Mesh::new(vec![[-10.,-10.,0.],[10.,-10.,0.],[0.,10.,0.]],vec![[0,2,1]]).unwrap();
        let p=Point::new(100.,100.);
        assert!(pick(&mesh,camera(),Projection::Orthographic,Section::default(),bounds(),p,true).is_some());
        assert!(pick(&mesh,camera(),Projection::Orthographic,Section::default(),bounds(),p,false).is_none());
    }
    #[test]fn distance_uses_original_coordinates_and_resets(){
        let mut m=Measurement::default();m.update(Event::Toggle);
        m.pick(Some(Hit{source:[100.,200.,300.],display:[0.;3]}));
        m.pick(Some(Hit{source:[103.,204.,300.],display:[0.1,0.,0.]}));
        assert_eq!(m.distance(),Some(5.));assert!(!m.millimetres);
        m.update(Event::Millimetres(true));assert!(m.millimetres);
        m.update(Event::Clear);assert_eq!(m.distance(),None);
        m.disable();assert!(!m.enabled);
        assert_eq!(m.markers(1.),[[0.;4];2]);
    }
    #[test]fn orthographic_pan_and_perspective_pick_match_projection(){
        let mesh=mesh();let mut c=camera();c.pan=[0.1,-0.1];
        for projection in [Projection::Orthographic,Projection::Perspective]{
            let hit=pick(&mesh,c,projection,Section::default(),bounds(),Point::new(120.,80.),true).unwrap();
            assert!(hit.source[0].abs()<1e-6&&hit.source[1].abs()<1e-6);
        }
    }
}
