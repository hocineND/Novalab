//! On-demand, read-only 2D intersection of the current clipping plane and
//! visible triangle surfaces. No mesh reconstruction or per-frame geometry work.
use std::{cell::RefCell,sync::{Arc,Weak}};
use iced::{Color,Element,Length,Point,Rectangle,Size};
use iced::advanced::{layout,Layout,widget::{self,Widget},renderer};
use iced::advanced::image::{self,Renderer as _};
use iced::advanced::text::{self,Renderer as _};
use iced::mouse;
use super::{Mesh,section::{Section,Event},scene::ModelStyle};

const WIDTH:u32=640;
const HEIGHT:u32=300;
const MAX_SEGMENTS:usize=100_000;
type Segment=[[f64;2];2];

fn intersection(p:[[f64;3];3],axis:usize,level:f64)->Option<Segment>{
    let d=p.map(|v|v[axis]-level);
    let uv:VecAxis=VecAxis::new(axis);
    // Ignore completely coplanar triangles: their internal diagonals are not
    // valid intersection contours. A shared coplanar edge may appear twice.
    if d.iter().all(|v|*v==0.0){return None;}
    if d.iter().all(|v|*v>0.0)||d.iter().all(|v|*v<0.0){return None;}
    let mut points=[[0.0;2];3];let mut len=0;
    for i in 0..3{
        let j=(i+1)%3;
        let point=if d[i]==0.0{Some(uv.project(p[i]))}
        else if (d[i]<0.0&&d[j]>0.0)||(d[i]>0.0&&d[j]<0.0){
            let t=d[i]/(d[i]-d[j]);
            Some(std::array::from_fn(|k|p[i][uv.0[k]]+(p[j][uv.0[k]]-p[i][uv.0[k]])*t))
        }else{None};
        if let Some(q)=point{
            if !points[..len].contains(&q){points[len]=q;len+=1;}
        }
    }
    if len==2{Some([points[0],points[1]])}else{None}
}
struct VecAxis([usize;2]);
impl VecAxis{
    fn new(axis:usize)->Self{Self(match axis{0=>[1,2],1=>[0,2],_=>[0,1]})}
    fn project(&self,p:[f64;3])->[f64;2]{[p[self.0[0]],p[self.0[1]]]}
}
fn visibility(mesh:&Mesh,styles:&[ModelStyle])->u8{
    let count=mesh.members.len().max(1);
    (0..count).fold(0u8,|mask,i|if styles.get(i).copied().unwrap_or_default().uniform()[3]>0.0{mask|(1u8<<i)}else{mask})
}
fn segments(mesh:&Mesh,plane:(usize,i32),mask:u8)->Result<(Vec<Segment>,usize),&'static str>{
    let (axis,offset)=plane;
    let level=f64::from(offset as f32*0.0051);
    let b=mesh.bounds();let center=b.center();let span=b.span();
    let mut lines=Vec::new();let mut coplanar=0usize;
    let mut member=0;
    for (index,face) in mesh.triangles().iter().enumerate(){
        while member+1<mesh.members.len()&&index>=mesh.members[member].end as usize/3{member+=1;}
        if mask&(1u8<<member)==0{continue;}
        // Normalize once using the same mesh center and span as the GPU.
        let p=face.map(|i|{
            let v=mesh.positions()[i as usize];
            std::array::from_fn(|a|f64::from(((v[a]-center[a])/span) as f32))
        });
        if p.iter().all(|v|v[axis]==level){coplanar+=1;continue;}
        if let Some(line)=intersection(p,axis,level){
            if lines.len()==MAX_SEGMENTS{return Err("Contour trop complexe (plus de 100 000 segments).");}
            lines.push(line);
        }
    }
    Ok((lines,coplanar))
}
fn raster(mesh:&Mesh,plane:(usize,i32),mask:u8)->(image::Handle,String){
    use resvg::tiny_skia::{Pixmap,Color as SkColor,Paint,PathBuilder,Stroke,Transform};
    let Some(mut map)=Pixmap::new(WIDTH,HEIGHT)else{return (image::Handle::from_rgba(1,1,vec![26,34,45,255]),"Coupe indisponible.".into());};
    map.fill(SkColor::from_rgba8(26,34,45,255));
    let scale=(HEIGHT-32) as f32;
    let (cx,cy)=(WIDTH as f32*0.5,HEIGHT as f32*0.5);
    let mut grid=PathBuilder::new();
    for i in -5..=5{
        let t=i as f32*scale*0.1;
        grid.move_to(cx+t,cy-scale*0.5);grid.line_to(cx+t,cy+scale*0.5);
        grid.move_to(cx-scale*0.5,cy+t);grid.line_to(cx+scale*0.5,cy+t);
    }
    let mut paint=Paint::default();paint.anti_alias=true;paint.set_color_rgba8(52,65,81,255);
    if let Some(path)=grid.finish(){map.stroke_path(&path,&paint,&Stroke{width:0.7,..Default::default()},Transform::identity(),None);}
    let status=match segments(mesh,plane,mask){
        Ok((lines,coplanar))=>{
            let mut contour=PathBuilder::new();
            for [[x,y],[u,v]] in &lines{
                contour.move_to(cx+*x as f32*scale,cy-*y as f32*scale);
                contour.line_to(cx+*u as f32*scale,cy-*v as f32*scale);
            }
            paint.set_color_rgba8(72,210,226,255);
            if let Some(path)=contour.finish(){map.stroke_path(&path,&paint,&Stroke{width:1.6,..Default::default()},Transform::identity(),None);}
            let mut message=if lines.is_empty(){"Aucun contour à cette position.".to_owned()}else{format!("{} segments d’intersection",lines.len())};
            if coplanar>0{message.push_str(&format!(" · {coplanar} triangles coplanaires ignorés"));}
            message
        },
        Err(error)=>error.to_owned(),
    };
    (image::Handle::from_rgba(WIDTH,HEIGHT,map.take()),status)
}
#[derive(Default)]
struct Cache{mesh:Weak<Mesh>,key:Option<((usize,i32),u8)>,image:Option<image::Handle>,status:String}
struct Contour{mesh:Arc<Mesh>,plane:(usize,i32),mask:u8}
impl Widget<Event,iced::Theme,iced::Renderer> for Contour{
    fn tag(&self)->widget::tree::Tag{widget::tree::Tag::of::<RefCell<Cache>>()}
    fn state(&self)->widget::tree::State{widget::tree::State::new(RefCell::new(Cache::default()))}
    fn size(&self)->Size<Length>{Size::new(Length::Fill,Length::Fixed(220.0))}
    fn layout(&mut self,_:&mut widget::Tree,_:&iced::Renderer,limits:&layout::Limits)->layout::Node{
        layout::Node::new(limits.resolve(Length::Fill,Length::Fixed(220.0),Size::new(440.0,220.0)))
    }
    fn draw(&self,tree:&widget::Tree,renderer:&mut iced::Renderer,_:&iced::Theme,_:&renderer::Style,layout:Layout<'_>,_:mouse::Cursor,viewport:&Rectangle){
        let bounds=layout.bounds();
        let Some(clip)=bounds.intersection(viewport)else{return;};
        let key=(self.plane,self.mask);
        let mut cache=tree.state.downcast_ref::<RefCell<Cache>>().borrow_mut();
        if cache.key!=Some(key)||!cache.mesh.upgrade().is_some_and(|m|Arc::ptr_eq(&m,&self.mesh)){
            let (handle,status)=raster(&self.mesh,self.plane,self.mask);
            cache.mesh=Arc::downgrade(&self.mesh);cache.key=Some(key);
            cache.image=Some(handle);cache.status=status;
        }
        let scale=(bounds.width/WIDTH as f32).min((bounds.height-20.0).max(0.0)/HEIGHT as f32);
        if scale<=0.0{return;}
        let (w,h)=(WIDTH as f32*scale,HEIGHT as f32*scale);
        let image_bounds=Rectangle{x:bounds.x+(bounds.width-w)*0.5,y:bounds.y,width:w,height:h};
        if let Some(handle)=&cache.image{renderer.draw_image(image::Image::new(handle.clone()),image_bounds,clip);}
        let font=renderer.default_font();
        renderer.fill_text(text::Text{content:cache.status.clone(),bounds:Size::new(bounds.width,20.0),size:11.0.into(),line_height:Default::default(),font,
            align_x:text::Alignment::Center,align_y:iced::alignment::Vertical::Center,shaping:text::Shaping::Basic,wrapping:text::Wrapping::None},
            Point::new(bounds.x+bounds.width*0.5,bounds.y+bounds.height-10.0),Color::WHITE,clip);
    }
}
pub(crate) fn view(mesh:Arc<Mesh>,section:Section,styles:&[ModelStyle])->Element<'static,Event>{
    use iced::widget::{column,container,text};
    let Some(plane)=section.plane()else{return iced::widget::Space::new().height(0).into();};
    let mask=visibility(&mesh,styles);
    let axes=VecAxis::new(plane.0).0.map(|a|["X","Y","Z"][a]);
    let widget:Element<'static,Event>=Element::new(Contour{mesh,plane,mask});
    container(column![text(format!("Coupe 2D · {} / {} · échelle relative",axes[0],axes[1])).size(13),widget].spacing(3))
        .padding(4).width(Length::Fill).style(|_:&iced::Theme|iced::widget::container::Style{
            background:Some(Color::from_rgb8(26,34,45).into()),text_color:Some(Color::WHITE),..Default::default()
        }).into()
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn cuts_triangle_and_ignores_vertex_touch_or_coplanar_face(){
        let line=intersection([[0.,0.,-1.],[2.,0.,1.],[0.,2.,1.]],2,0.).unwrap();
        assert_eq!(line,[[1.,0.],[0.,1.]]);
        assert!(intersection([[0.,0.,0.],[1.,0.,1.],[0.,1.,1.]],2,0.).is_none());
        assert!(intersection([[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]],2,0.).is_none());
        assert_eq!(intersection([[0.,0.,0.],[1.,0.,0.],[0.,1.,1.]],2,0.).unwrap(),[[0.,0.],[1.,0.]]);
    }
    #[test]fn respects_aggregate_visibility_and_empty_slice(){
        let m=Mesh::new(vec![[0.,0.,-1.],[2.,0.,1.],[0.,2.,1.]],vec![[0,1,2]]).unwrap();
        assert_eq!(segments(&m,(2,0),1).unwrap().0.len(),1);
        assert!(segments(&m,(2,0),0).unwrap().0.is_empty());
        assert!(segments(&m,(2,100),1).unwrap().0.is_empty());
        assert_eq!(visibility(&m,&[ModelStyle{visible:false,..Default::default()}]),0);
    }
}
