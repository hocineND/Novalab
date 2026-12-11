//! Small, read-only orientation cube. Uses exactly the existing mesh camera
//! convention and OrientMesh messages; never modifies scene geometry.
use std::cell::RefCell;
use iced::{Color,Element,Event,Length,Point,Rectangle,Size};
use iced::advanced::{layout,Layout,widget::{self,Widget},renderer,Clipboard,Shell};
use iced::advanced::image::{self,Renderer as _};
use iced::advanced::text::{self,Renderer as _};
use iced::{event,mouse,touch};
use crate::Message;

const SIDE:f32=104.0;
const PIXELS:u32=208;
const FACES:[(&str,&str,usize,f32);6]=[
    ("Face","Face",2,1.0),("Arrière","Arr.",2,-1.0),
    ("Gauche","G.",0,-1.0),("Droite","D.",0,1.0),
    ("Dessus","Haut",1,1.0),("Dessous","Bas",1,-1.0),
];

#[derive(Debug,Clone,Copy)]
struct Face{view:&'static str,label:&'static str,points:[Point;4],depth:f32}
impl Face{
    fn contains(&self,p:Point)->bool{
        let mut positive=false;let mut negative=false;
        for i in 0..4{
            let a=self.points[i];let b=self.points[(i+1)%4];
            let cross=(b.x-a.x)*(p.y-a.y)-(b.y-a.y)*(p.x-a.x);
            positive|=cross>0.0001;negative|=cross< -0.0001;
        }
        !(positive&&negative)
    }
    fn center(&self)->Point{
        Point::new(self.points.iter().map(|p|p.x).sum::<f32>()*0.25,self.points.iter().map(|p|p.y).sum::<f32>()*0.25)
    }
}
fn rotate([x,y,z]:[f32;3],yaw:f32,pitch:f32)->[f32;3]{
    let (sy,cy)=yaw.sin_cos();let (sp,cp)=pitch.sin_cos();
    let d=x*sy+z*cy;
    [x*cy-z*sy,y*cp-d*sp,y*sp+d*cp]
}
fn faces(yaw:f32,pitch:f32)->Vec<Face>{
    if !yaw.is_finite()||!pitch.is_finite(){return Vec::new();}
    let mut result=Vec::with_capacity(3);
    for (view,label,axis,sign) in FACES{
        let mut normal=[0.0;3];normal[axis]=sign;
        let depth=rotate(normal,yaw,pitch)[2];
        if depth<=0.015{continue;}
        let u=(axis+1)%3;let v=(axis+2)%3;
        let points=[[-1.,-1.],[1.,-1.],[1.,1.],[-1.,1.]].map(|[a,b]|{
            let mut p=normal;p[u]=a;p[v]=b;
            let [x,y,_]=rotate(p,yaw,pitch);
            Point::new(SIDE*0.5+x*27.,SIDE*0.5-y*27.)
        });
        result.push(Face{view,label,points,depth});
    }
    result.sort_by(|a,b|a.depth.total_cmp(&b.depth));result
}
fn hit(faces:&[Face],p:Point)->Option<&'static str>{
    faces.iter().rev().find(|f|f.contains(p)).map(|f|f.view)
}
fn local(bounds:Rectangle,p:Point)->Option<Point>{
    if !bounds.contains(p)||bounds.width<=0.0||bounds.height<=0.0{return None;}
    Some(Point::new((p.x-bounds.x)*SIDE/bounds.width,(p.y-bounds.y)*SIDE/bounds.height))
}
fn raster(faces:&[Face],selected:&str,hover:Option<&str>)->image::Handle{
    use resvg::tiny_skia::{Pixmap,Color as SkColor,Paint,PathBuilder,FillRule,Stroke,Transform};
    let Some(mut map)=Pixmap::new(PIXELS,PIXELS)else{return image::Handle::from_rgba(1,1,vec![26,34,45,255]);};
    map.fill(SkColor::from_rgba8(26,34,45,255));
    for f in faces{
        let mut path=PathBuilder::new();
        path.move_to(f.points[0].x,f.points[0].y);
        for p in &f.points[1..]{path.line_to(p.x,p.y);}
        path.close();let Some(path)=path.finish()else{continue;};
        let mut paint=Paint::default();paint.anti_alias=true;
        let shade=(105.0+f.depth*70.0) as u8;
        let rgb=if hover==Some(f.view){[168,145,214]}else if selected==f.view{[126,94,181]}else{[shade,shade.saturating_add(12),shade.saturating_add(25)]};
        paint.set_color_rgba8(rgb[0],rgb[1],rgb[2],255);
        let scale=Transform::from_scale(2.0,2.0);
        map.fill_path(&path,&paint,FillRule::Winding,scale,None);
        paint.set_color_rgba8(215,222,235,255);
        map.stroke_path(&path,&paint,&Stroke{width:0.8,..Default::default()},scale,None);
    }
    // Opaque background: premultiplied and ordinary RGBA are identical.
    image::Handle::from_rgba(PIXELS,PIXELS,map.take())
}

#[derive(Default)]
struct Cache{key:Option<(u32,u32,Option<&'static str>)>,image:Option<image::Handle>,finger:Option<(touch::Finger,&'static str)>}
pub(crate) struct Cube{yaw:f32,pitch:f32}
impl Cube{
    pub(crate) fn new(yaw:f32,pitch:f32)->Self{Self{yaw,pitch}}
    fn hit(&self,bounds:Rectangle,p:Point)->Option<&'static str>{
        hit(&faces(self.yaw,self.pitch),local(bounds,p)?)
    }
}
impl Widget<Message,iced::Theme,iced::Renderer> for Cube{
    fn tag(&self)->widget::tree::Tag{widget::tree::Tag::of::<RefCell<Cache>>()}
    fn state(&self)->widget::tree::State{widget::tree::State::new(RefCell::new(Cache::default()))}
    fn size(&self)->Size<Length>{Size::new(Length::Fixed(SIDE),Length::Fixed(SIDE))}
    fn layout(&self,_:&mut widget::Tree,_:&iced::Renderer,limits:&layout::Limits)->layout::Node{
        layout::Node::new(limits.resolve(Length::Fixed(SIDE),Length::Fixed(SIDE),Size::new(SIDE,SIDE)))
    }
    fn draw(&self,tree:&widget::Tree,renderer:&mut iced::Renderer,_:&iced::Theme,_:&renderer::Style,layout:Layout<'_>,cursor:mouse::Cursor,viewport:&Rectangle){
        let bounds=layout.bounds();
        let Some(clip)=bounds.intersection(viewport)else{return;};
        let faces=faces(self.yaw,self.pitch);
        let hover=cursor.position().and_then(|p|local(bounds,p)).and_then(|p|hit(&faces,p));
        let key=(self.yaw.to_bits(),self.pitch.to_bits(),hover);
        let mut cache=tree.state.downcast_ref::<RefCell<Cache>>().borrow_mut();
        if cache.key!=Some(key){
            cache.image=Some(raster(&faces,super::gpu::current_orientation(self.yaw,self.pitch),hover));
            cache.key=Some(key);
        }
        if let Some(handle)=&cache.image{renderer.draw_image(image::Image::new(handle.clone()),bounds);}
        let font=renderer.default_font();
        for f in faces{
            if f.depth<0.30{continue;}
            let p=f.center();
            let position=Point::new(bounds.x+p.x*bounds.width/SIDE,bounds.y+p.y*bounds.height/SIDE);
            renderer.fill_text(text::Text{content:f.label.to_owned(),bounds:Size::new(50.0,18.0),size:11.0.into(),line_height:Default::default(),font,
                horizontal_alignment:iced::alignment::Horizontal::Center,vertical_alignment:iced::alignment::Vertical::Center,
                shaping:text::Shaping::Basic,wrapping:text::Wrapping::None},position,Color::WHITE,clip);
        }
    }
    fn on_event(&mut self,tree:&mut widget::Tree,event:Event,layout:Layout<'_>,cursor:mouse::Cursor,_:&iced::Renderer,_:&mut dyn Clipboard,shell:&mut Shell<'_,Message>,_:&Rectangle)->event::Status{
        let bounds=layout.bounds();
        let mut cache=tree.state.downcast_ref::<RefCell<Cache>>().borrow_mut();
        match event{
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))=>{
                if let Some(view)=cursor.position().and_then(|p|self.hit(bounds,p)){
                    shell.publish(Message::OrientMesh(view));return event::Status::Captured;
                }
            },
            Event::Touch(touch::Event::FingerPressed{id,position})=>{
                if let Some(view)=self.hit(bounds,position){cache.finger=Some((id,view));return event::Status::Captured;}
            },
            Event::Touch(touch::Event::FingerLifted{id,position})=>{
                if let Some((finger,view))=cache.finger{
                    if id==finger{cache.finger=None;if self.hit(bounds,position)==Some(view){shell.publish(Message::OrientMesh(view));}return event::Status::Captured;}
                }
            },
            Event::Touch(touch::Event::FingerLost{id,..})=>{
                if cache.finger.is_some_and(|(finger,_)|finger==id){cache.finger=None;return event::Status::Captured;}
            },
            _=>{}
        }
        event::Status::Ignored
    }
    fn mouse_interaction(&self,_:&widget::Tree,layout:Layout<'_>,cursor:mouse::Cursor,_:&Rectangle,_:&iced::Renderer)->mouse::Interaction{
        if cursor.position().and_then(|p|self.hit(layout.bounds(),p)).is_some(){mouse::Interaction::Pointer}else{mouse::Interaction::default()}
    }
}
impl From<Cube> for Element<'static,Message>{
    fn from(cube:Cube)->Self{Element::new(cube)}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn cube_matches_each_existing_standard_view(){
        for name in super::super::gpu::VIEWS{
            let (yaw,pitch)=super::super::gpu::orientation(name).unwrap();
            let faces=faces(yaw,pitch);
            assert_eq!(faces.len(),1);assert_eq!(hit(&faces,Point::new(SIDE/2.,SIDE/2.)),Some(name));
            assert_eq!(hit(&faces,Point::new(0.,0.)),None);
        }
    }
    #[test]fn free_orbit_exposes_selectable_faces(){
        let faces=faces(0.65,0.38);assert_eq!(faces.len(),3);
        for face in &faces{assert_eq!(hit(&faces,face.center()),Some(face.view));}
        assert!(super::faces(f32::NAN,0.).is_empty());
    }
}
