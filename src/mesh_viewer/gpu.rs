//! Native, on-demand Iced 0.13 / wgpu 0.19 surface viewer.
//! A shared indexed buffer with independently styled draw ranges; uploaded only on geometry change.
//! No external GPU device, recurring frame timer, or changes to source geometry.
use std::sync::{Arc,Weak};
use iced::{mouse,Point,Rectangle};
use iced::advanced::Shell;
use iced::widget::shader::{self,wgpu,Viewport};
use wgpu::util::DeviceExt;
use crate::Message;
use super::{Mesh,scene::{ModelStyle,MAX_MODELS}};

#[derive(Debug,Clone,Copy)]
pub(crate) struct Camera {pub yaw:f32,pub pitch:f32,pub zoom:f32,pub pan:[f32;2]}
/// File-coordinate orientations only, never inferred anatomical directions.
pub(crate) const VIEWS:[&str;6]=["Face","Arrière","Gauche","Droite","Dessus","Dessous"];
pub(crate) fn orientation(name:&str)->Option<(f32,f32)>{
    use std::f32::consts::{PI,FRAC_PI_2};
    Some(match name{
        "Face"=>(0.0,0.0),
        "Arrière"=>(PI,0.0),
        "Gauche"=>(-FRAC_PI_2,0.0),
        "Droite"|"Côté"=>(FRAC_PI_2,0.0),
        "Dessus"=>(0.0,FRAC_PI_2),
        "Dessous"=>(0.0,-FRAC_PI_2),
        _=>return None,
    })
}
/// Derive the displayed orientation from the actual camera, not a second
/// selection state. Panning and zooming do not change the viewing direction.
pub(crate) fn current_orientation(yaw:f32,pitch:f32)->&'static str{
    use std::f32::consts::{PI,TAU};
    if !yaw.is_finite()||!pitch.is_finite(){return "Libre";}
    let near=|a:f32,b:f32|((a-b+PI).rem_euclid(TAU)-PI).abs()<0.0001;
    VIEWS.into_iter().find(|name|orientation(name).is_some_and(|(y,p)|near(yaw,y)&&near(pitch,p))).unwrap_or("Libre")
}
/// Right drag matches the lab's existing 3Shape convention.
/// Left or middle drag translates instead of orbiting.
fn pans(button:mouse::Button)->bool{button!=mouse::Button::Right}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
pub(crate) enum DisplayMode{#[default] Solid,ScanColors,Wireframe}
impl std::fmt::Display for DisplayMode{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{
        f.write_str(match self{Self::Solid=>"Solide",Self::ScanColors=>"Couleurs du scan",Self::Wireframe=>"Filaire"})
    }
}
pub(crate) struct ModelView {pub mesh:Arc<Mesh>,pub camera:Camera,pub owner:Option<i64>,pub asset:i64,pub expanded:bool,pub mode:DisplayMode,pub styles:Vec<ModelStyle>}
#[derive(Default)]
pub(crate) struct Input {drag:Option<(mouse::Button,Point)>,model:Option<(Option<i64>,i64)>}

impl shader::Program<Message> for ModelView{
    type State=Input;
    type Primitive=Surface;
    fn update(&self,s:&mut Input,event:shader::Event,bounds:Rectangle,cursor:mouse::Cursor,_shell:&mut Shell<'_,Message>)->(iced::event::Status,Option<Message>){
        use mouse::{Button,Event,ScrollDelta};
        use iced::event::Status::{Captured,Ignored};
        let model=(self.owner,self.asset);
        if s.model!=Some(model){s.model=Some(model);s.drag=None;}
        let over=cursor.is_over(bounds);
        match event{
            shader::Event::Mouse(Event::ButtonPressed(button @ (Button::Left|Button::Right|Button::Middle))) if over=>{
                if let Some(p)=cursor.position(){s.drag=Some((button,p));return (Captured,None);}
            },
            shader::Event::Mouse(Event::ButtonReleased(button))=>{
                if s.drag.is_some_and(|(b,_)|b==button){s.drag=None;return (Captured,None);}
            },
            shader::Event::Mouse(Event::CursorLeft)=>{s.drag=None;},
            shader::Event::Mouse(Event::CursorMoved{position})=>{
                if let Some((button,last))=s.drag{
                    s.drag=Some((button,position));
                    let dx=(position.x-last.x).clamp(-100.0,100.0);
                    let dy=(position.y-last.y).clamp(-100.0,100.0);
                    if dx.is_finite()&&dy.is_finite(){return (Captured,Some(Message::MeshDrag(self.owner,self.asset,dx,dy,pans(button))));}
                }
            },
            shader::Event::Mouse(Event::WheelScrolled{delta}) if over=>{
                let steps=match delta{ScrollDelta::Lines{y,..}=>y,ScrollDelta::Pixels{y,..}=>y/40.0};
                if steps.is_finite()&&steps!=0.0{return (Captured,Some(Message::MeshWheel(self.owner,self.asset,steps.clamp(-5.0,5.0))));}
            },
            shader::Event::Keyboard(iced::keyboard::Event::KeyPressed{key,modifiers,..}) if over&&!modifiers.control()&&!modifiers.alt()&&!modifiers.logo()=>{
                use iced::keyboard::{Key,key::Named};
                if matches!(&key,Key::Named(Named::Escape))&&self.expanded{return (Captured,Some(Message::MeshExpand));}
                if matches!(&key,Key::Named(Named::Home))||matches!(&key,Key::Character(c) if c.eq_ignore_ascii_case("f")){return (Captured,Some(Message::ResetMesh));}
            },
            _=>{}
        }
        (Ignored,None)
    }
    fn draw(&self,_:&Input,_:mouse::Cursor,_:Rectangle)->Surface{
        Surface{mesh:Arc::clone(&self.mesh),camera:self.camera,mode:self.mode,styles:self.styles.clone()}
    }
    fn mouse_interaction(&self,s:&Input,bounds:Rectangle,cursor:mouse::Cursor)->mouse::Interaction{
        if s.drag.is_some(){mouse::Interaction::Grabbing}else if cursor.is_over(bounds){mouse::Interaction::Grab}else{mouse::Interaction::default()}
    }
}
#[derive(Debug)]
pub(crate) struct Surface{mesh:Arc<Mesh>,camera:Camera,mode:DisplayMode,styles:Vec<ModelStyle>}
struct Buffers{source:Weak<Mesh>,vertices:wgpu::Buffer,indices:wgpu::Buffer,count:u32,edges:Option<wgpu::Buffer>}
struct Gpu{
    format:wgpu::TextureFormat,pipeline:wgpu::RenderPipeline,transparent:wgpu::RenderPipeline,wire:wgpu::RenderPipeline,wire_transparent:wgpu::RenderPipeline,uniform:wgpu::Buffer,group:wgpu::BindGroup,
    depth:Option<([u32;2],wgpu::TextureView)>,mesh:Option<Buffers>,
}
fn floats(values:&[f32])->Vec<u8>{values.iter().flat_map(|v|v.to_ne_bytes()).collect()}
const STRIDE:usize=28;
const CAMERA_BYTES:u64=(48+MAX_MODELS*16) as u64;
#[derive(Debug,Clone,Copy)]
struct Draw{index:u32,first:u32,end:u32,alpha:f32,depth:f32}
fn draw_ranges(mesh:&Mesh,camera:Camera,styles:&[ModelStyle])->Vec<Draw>{
    if mesh.members.is_empty(){return vec![Draw{index:0,first:0,end:(mesh.triangles().len()*3) as u32,alpha:1.0,depth:0.0}];}
    let mut draws:Vec<_>=mesh.members.iter().enumerate().filter_map(|(i,m)|{
        let style=styles.get(i).copied().unwrap_or_default();
        let alpha=style.uniform()[3];
        if alpha<=0.0{return None;}
        let [x,y,z]=mesh.display_position(m.center);
        let depth=y*camera.pitch.sin()+(x*camera.yaw.sin()+z*camera.yaw.cos())*camera.pitch.cos();
        Some(Draw{index:i as u32,first:m.first,end:m.end,alpha,depth})
    }).collect();
    // Opaque first; translucent objects approximately back-to-front by center.
    draws.sort_by(|a,b|(a.alpha<1.0).cmp(&(b.alpha<1.0)).then_with(||a.depth.total_cmp(&b.depth)));
    draws
}
fn normalize(v:[f32;3])->[f32;3]{
    let l=(v[0]*v[0]+v[1]*v[1]+v[2]*v[2]).sqrt();
    if l.is_finite()&&l>1e-20{v.map(|x|x/l)}else{[0.0;3]}
}
fn normals(positions:&[[f32;3]],triangles:&[[u32;3]])->Vec<[f32;3]>{
    let mut result=vec![[0.0f32;3];positions.len()];
    for &[a,b,c] in triangles{
        let (p,q,r)=(positions[a as usize],positions[b as usize],positions[c as usize]);
        let u:[f32;3]=std::array::from_fn(|i|q[i]-p[i]);
        let v:[f32;3]=std::array::from_fn(|i|r[i]-p[i]);
        let n=[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];
        for i in [a,b,c]{for axis in 0..3{result[i as usize][axis]+=n[axis];}}
    }
    for n in &mut result{*n=normalize(*n);}
    result
}
fn vertex_bytes(mesh:&Mesh)->Vec<u8>{
    let positions:Vec<_>=mesh.positions().iter().map(|&p|mesh.display_position(p)).collect();
    let normals=normals(&positions,mesh.triangles());
    let mut bytes=Vec::with_capacity(positions.len()*STRIDE);
    for (i,p) in positions.iter().enumerate(){
        for value in p.iter().chain(normals[i].iter()){bytes.extend_from_slice(&value.to_ne_bytes());}
        let rgb=mesh.colors().map(|c|c[i]).unwrap_or([222,212,189]);
        bytes.extend_from_slice(&[rgb[0],rgb[1],rgb[2],255]);
    }
    bytes
}
fn edge_bytes(triangles:&[[u32;3]])->Vec<u8>{
    let mut bytes=Vec::with_capacity(triangles.len()*24);
    for &[a,b,c] in triangles{for i in [a,b,b,c,c,a]{bytes.extend_from_slice(&i.to_ne_bytes());}}
    bytes
}
impl Gpu{
    fn new(device:&wgpu::Device,format:wgpu::TextureFormat)->Self{
        let uniform=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Novalab camera"),size:CAMERA_BYTES,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let bindings=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Novalab mesh camera"),entries:&[wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::VERTEX_FRAGMENT,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None}]});
        let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Novalab camera group"),layout:&bindings,entries:&[wgpu::BindGroupEntry{binding:0,resource:uniform.as_entire_binding()}]});
        let layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Novalab surface layout"),bind_group_layouts:&[&bindings],push_constant_ranges:&[]});
        let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("Novalab surface shader"),source:wgpu::ShaderSource::Wgsl(include_str!("surface.wgsl").into())});
        let make_pipeline=|topology,fragment:&str,translucent:bool|device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{
            label:Some("Novalab mesh"),layout:Some(&layout),
            vertex:wgpu::VertexState{module:&shader,entry_point:"vs_main",buffers:&[wgpu::VertexBufferLayout{array_stride:STRIDE as u64,step_mode:wgpu::VertexStepMode::Vertex,attributes:&[
                wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x3,offset:0,shader_location:0},
                wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x3,offset:12,shader_location:1},
                wgpu::VertexAttribute{format:wgpu::VertexFormat::Unorm8x4,offset:24,shader_location:2}
            ]}]},
            primitive:wgpu::PrimitiveState{topology,cull_mode:None,..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:!translucent,depth_compare:wgpu::CompareFunction::LessEqual,stencil:Default::default(),bias:Default::default()}),
            multisample:wgpu::MultisampleState::default(),
            fragment:Some(wgpu::FragmentState{module:&shader,entry_point:fragment,targets:&[Some(wgpu::ColorTargetState{format,blend:translucent.then_some(wgpu::BlendState::ALPHA_BLENDING),write_mask:wgpu::ColorWrites::ALL})]}),multiview:None
        });
        let pipeline=make_pipeline(wgpu::PrimitiveTopology::TriangleList,"fs_main",false);
        let transparent=make_pipeline(wgpu::PrimitiveTopology::TriangleList,"fs_main",true);
        let wire=make_pipeline(wgpu::PrimitiveTopology::LineList,"fs_wire",false);
        let wire_transparent=make_pipeline(wgpu::PrimitiveTopology::LineList,"fs_wire",true);
        Self{format,pipeline,transparent,wire,wire_transparent,uniform,group,depth:None,mesh:None}
    }
    fn upload(&mut self,device:&wgpu::Device,mesh:&Arc<Mesh>){
        if self.mesh.as_ref().and_then(|b|b.source.upgrade()).is_some_and(|m|Arc::ptr_eq(&m,mesh)){return;}
        self.mesh=None;
        let vsize=mesh.positions().len()*STRIDE;
        let isize=mesh.triangles().len()*12;
        if vsize as u64>device.limits().max_buffer_size||isize as u64>device.limits().max_buffer_size{return;}
        let v=vertex_bytes(mesh);
        let vertices=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Novalab normalized positions"),contents:&v,usage:wgpu::BufferUsages::VERTEX});
        drop(v);
        let mut i=Vec::with_capacity(isize);
        for face in mesh.triangles(){for index in face{i.extend_from_slice(&index.to_ne_bytes());}}
        let indices=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Novalab triangle indices"),contents:&i,usage:wgpu::BufferUsages::INDEX});
        self.mesh=Some(Buffers{source:Arc::downgrade(mesh),vertices,indices,count:(mesh.triangles().len()*3) as u32,edges:None});
    }
    fn resize(&mut self,device:&wgpu::Device,size:[u32;2]){
        if self.depth.as_ref().is_some_and(|(old,_)|*old==size){return;}
        let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("Novalab depth buffer"),size:wgpu::Extent3d{width:size[0],height:size[1],depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Depth32Float,usage:wgpu::TextureUsages::RENDER_ATTACHMENT,view_formats:&[]});
        self.depth=Some((size,texture.create_view(&wgpu::TextureViewDescriptor::default())));
    }
}
impl shader::Primitive for Surface{
    fn prepare(&self,device:&wgpu::Device,queue:&wgpu::Queue,format:wgpu::TextureFormat,storage:&mut shader::Storage,bounds:&Rectangle,viewport:&Viewport){
        if !storage.get::<Gpu>().is_some_and(|g|g.format==format){storage.store(Gpu::new(device,format));}
        let gpu=storage.get_mut::<Gpu>().unwrap();
        let size=viewport.physical_size();if size.width==0||size.height==0{return;}
        gpu.resize(device,[size.width,size.height]);gpu.upload(device,&self.mesh);
        if self.mode==DisplayMode::Wireframe{
            if let Some(b)=gpu.mesh.as_mut(){
                if b.edges.is_none()&&(self.mesh.triangles().len()*24) as u64<=device.limits().max_buffer_size{
                    b.edges=Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Novalab wire edges"),contents:&edge_bytes(self.mesh.triangles()),usage:wgpu::BufferUsages::INDEX}));
                }
            }
        }
        let scale=viewport.scale_factor() as f32;
        let (w,h)=(bounds.width*scale,bounds.height*scale);
        let center_x=(bounds.x*scale+w*0.5)/size.width as f32*2.0-1.0;
        let center_y=1.0-(bounds.y*scale+h*0.5)/size.height as f32*2.0;
        let span=w.min(h).max(1.0)*1.5*self.camera.zoom;
        let c=self.camera;
        let values=[c.yaw.cos(),c.yaw.sin(),c.pitch.cos(),c.pitch.sin(),
            center_x+2.0*c.pan[0]*w/size.width as f32,center_y-2.0*c.pan[1]*h/size.height as f32,
            span/size.width as f32,span/size.height as f32,if self.mode==DisplayMode::ScanColors{1.0}else{0.0},0.0,0.0,0.0];
        let mut values=values.to_vec();
        for index in 0..MAX_MODELS{
            values.extend_from_slice(&self.styles.get(index).copied().unwrap_or_default().uniform());
        }
        queue.write_buffer(&gpu.uniform,0,&floats(&values));
    }
    fn render(&self,encoder:&mut wgpu::CommandEncoder,storage:&shader::Storage,target:&wgpu::TextureView,clip:&Rectangle<u32>){
        let Some(gpu)=storage.get::<Gpu>()else{return;};
        let (Some((size,depth)),Some(mesh))=(&gpu.depth,&gpu.mesh)else{return;};
        if !mesh.source.upgrade().is_some_and(|m|Arc::ptr_eq(&m,&self.mesh)){return;}
        if clip.width==0||clip.height==0||clip.x.saturating_add(clip.width)>size[0]||clip.y.saturating_add(clip.height)>size[1]{return;}
        let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{
            label:Some("Novalab mesh pass"),color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:target,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}})],
            depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment{view:depth,depth_ops:Some(wgpu::Operations{load:wgpu::LoadOp::Clear(1.0),store:wgpu::StoreOp::Discard}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None});
        pass.set_scissor_rect(clip.x,clip.y,clip.width,clip.height);
        pass.set_vertex_buffer(0,mesh.vertices.slice(..));
        let draws=draw_ranges(&self.mesh,self.camera,&self.styles);
        if self.mode==DisplayMode::Wireframe{
            if let Some(edges)=&mesh.edges{
                pass.set_index_buffer(edges.slice(..),wgpu::IndexFormat::Uint32);
                for d in draws{
                    pass.set_pipeline(if d.alpha<1.0{&gpu.wire_transparent}else{&gpu.wire});pass.set_bind_group(0,&gpu.group,&[]);
                    pass.draw_indexed(d.first*2..d.end*2,0,d.index..d.index+1);
                }
            }
        }else{
            pass.set_index_buffer(mesh.indices.slice(..),wgpu::IndexFormat::Uint32);
            for d in draws{
                pass.set_pipeline(if d.alpha<1.0{&gpu.transparent}else{&gpu.pipeline});pass.set_bind_group(0,&gpu.group,&[]);
                pass.draw_indexed(d.first..d.end,0,d.index..d.index+1);
            }
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn six_file_coordinate_views_and_unknown_name(){
        use std::f32::consts::{PI,FRAC_PI_2};
        assert_eq!(VIEWS.len(),6);
        assert!(VIEWS.iter().all(|v|orientation(v).is_some()));
        assert_eq!(orientation("Face"),Some((0.0,0.0)));
        assert_eq!(orientation("Arrière"),Some((PI,0.0)));
        assert_eq!(orientation("Gauche"),Some((-FRAC_PI_2,0.0)));
        assert_eq!(orientation("Droite"),Some((FRAC_PI_2,0.0)));
        assert_eq!(orientation("Dessus"),Some((0.0,FRAC_PI_2)));
        assert_eq!(orientation("Dessous"),Some((0.0,-FRAC_PI_2)));
        assert_eq!(orientation("invalid"),None);
    }
    #[test]fn orientation_label_follows_camera(){
        use std::f32::consts::{TAU,FRAC_PI_2};
        for name in VIEWS{
            let (yaw,pitch)=orientation(name).unwrap();
            assert_eq!(current_orientation(yaw,pitch),name);
            assert_eq!(current_orientation(yaw+TAU,pitch+TAU),name);
        }
        assert_eq!(current_orientation(-FRAC_PI_2,0.0),"Gauche");
        assert_eq!(current_orientation(0.65,0.38),"Libre");
        assert_eq!(current_orientation(-FRAC_PI_2+0.008,0.0),"Libre");
        assert_eq!(current_orientation(f32::NAN,0.0),"Libre");
    }
    #[test]fn mouse_convention_matches_lab(){
        assert!(!pans(mouse::Button::Right));
        assert!(pans(mouse::Button::Left));
        assert!(pans(mouse::Button::Middle));
    }
    #[test]fn smooth_normals_and_vertex_layout(){
        let m=Mesh::new(vec![[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]],vec![[0,1,2]]).unwrap().with_colors(vec![[17,38,61];3]).unwrap();
        let p:Vec<_>=m.positions().iter().map(|&p|m.display_position(p)).collect();
        assert_eq!(normals(&p,m.triangles()),vec![[0.,0.,1.];3]);
        let bytes=vertex_bytes(&m);assert_eq!(bytes.len(),3*STRIDE);assert_eq!(&bytes[24..28],&[17,38,61,255]);
        assert_eq!(edge_bytes(m.triangles()).len(),24);
        assert_eq!(normalize([0.;3]),[0.;3]);
    }
    #[test]fn draw_order_and_visibility_are_independent_of_geometry(){
        use super::super::scene::Assembly;
        let mut a=Assembly::default();
        for z in [0.,1.,2.]{
            a.push(&Mesh::new(vec![[0.,0.,z],[1.,0.,z],[0.,1.,z]],vec![[0,1,2]]).unwrap()).unwrap();
        }
        let m=a.finish().unwrap();
        let c=Camera{yaw:0.,pitch:0.,zoom:1.,pan:[0.;2]};
        let mut styles=vec![ModelStyle::default();3];styles[0].opacity=50;styles[2].visible=false;
        let d=draw_ranges(&m,c,&styles);
        assert_eq!(d.len(),2);assert_eq!(d[0].index,1);assert_eq!(d[1].index,0);assert_eq!(d[1].first,0);assert_eq!(d[1].end,3);
        assert_eq!(CAMERA_BYTES,176);
    }
    #[test]fn uniform_bytes_match_wgsl_layout(){
        let values=[1.0f32,0.0,1.0,0.0,0.0,0.0,0.5,0.5,0.0,0.0,0.0,0.0];
        let bytes=floats(&values);
        assert_eq!(bytes.len(),48);
        assert_eq!(&bytes[..4],&1.0f32.to_ne_bytes());
        assert_eq!(&bytes[24..28],&0.5f32.to_ne_bytes());
    }
}
