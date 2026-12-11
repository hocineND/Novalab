//! Native, on-demand Iced 0.13 / wgpu 0.19 surface viewer.
//! One visible mesh at a time; indexed geometry uploaded only on model change.
//! No external GPU device, recurring frame timer, or changes to source geometry.
use std::sync::{Arc,Weak};
use iced::{mouse,Point,Rectangle};
use iced::advanced::Shell;
use iced::widget::shader::{self,wgpu,Viewport};
use wgpu::util::DeviceExt;
use crate::Message;
use super::Mesh;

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
/// Right drag matches the lab's existing 3Shape convention.
/// Left or middle drag translates instead of orbiting.
fn pans(button:mouse::Button)->bool{button!=mouse::Button::Right}
pub(crate) struct ModelView {pub mesh:Arc<Mesh>,pub camera:Camera,pub owner:Option<i64>,pub asset:i64,pub expanded:bool}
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
        Surface{mesh:Arc::clone(&self.mesh),camera:self.camera}
    }
    fn mouse_interaction(&self,s:&Input,bounds:Rectangle,cursor:mouse::Cursor)->mouse::Interaction{
        if s.drag.is_some(){mouse::Interaction::Grabbing}else if cursor.is_over(bounds){mouse::Interaction::Grab}else{mouse::Interaction::default()}
    }
}
#[derive(Debug)]
pub(crate) struct Surface{mesh:Arc<Mesh>,camera:Camera}
struct Buffers{source:Weak<Mesh>,vertices:wgpu::Buffer,indices:wgpu::Buffer,count:u32}
struct Gpu{
    format:wgpu::TextureFormat,pipeline:wgpu::RenderPipeline,uniform:wgpu::Buffer,group:wgpu::BindGroup,
    depth:Option<([u32;2],wgpu::TextureView)>,mesh:Option<Buffers>,
}
fn floats(values:&[f32])->Vec<u8>{values.iter().flat_map(|v|v.to_ne_bytes()).collect()}
impl Gpu{
    fn new(device:&wgpu::Device,format:wgpu::TextureFormat)->Self{
        let uniform=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Novalab camera"),size:48,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let bindings=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Novalab mesh camera"),entries:&[wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::VERTEX_FRAGMENT,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None}]});
        let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Novalab camera group"),layout:&bindings,entries:&[wgpu::BindGroupEntry{binding:0,resource:uniform.as_entire_binding()}]});
        let layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Novalab surface layout"),bind_group_layouts:&[&bindings],push_constant_ranges:&[]});
        let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("Novalab surface shader"),source:wgpu::ShaderSource::Wgsl(include_str!("surface.wgsl").into())});
        let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{
            label:Some("Novalab shaded mesh"),layout:Some(&layout),
            vertex:wgpu::VertexState{module:&shader,entry_point:"vs_main",buffers:&[wgpu::VertexBufferLayout{array_stride:12,step_mode:wgpu::VertexStepMode::Vertex,attributes:&[wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x3,offset:0,shader_location:0}]}]},
            primitive:wgpu::PrimitiveState{topology:wgpu::PrimitiveTopology::TriangleList,cull_mode:None,..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:true,depth_compare:wgpu::CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
            multisample:wgpu::MultisampleState::default(),
            fragment:Some(wgpu::FragmentState{module:&shader,entry_point:"fs_main",targets:&[Some(wgpu::ColorTargetState{format,blend:None,write_mask:wgpu::ColorWrites::ALL})]}),multiview:None
        });
        Self{format,pipeline,uniform,group,depth:None,mesh:None}
    }
    fn upload(&mut self,device:&wgpu::Device,mesh:&Arc<Mesh>){
        if self.mesh.as_ref().and_then(|b|b.source.upgrade()).is_some_and(|m|Arc::ptr_eq(&m,mesh)){return;}
        self.mesh=None;
        let vsize=mesh.positions().len()*12;
        let isize=mesh.triangles().len()*12;
        if vsize as u64>device.limits().max_buffer_size||isize as u64>device.limits().max_buffer_size{return;}
        let mut v=Vec::with_capacity(vsize);
        for &p in mesh.positions(){for coord in mesh.display_position(p){v.extend_from_slice(&coord.to_ne_bytes());}}
        let vertices=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Novalab normalized positions"),contents:&v,usage:wgpu::BufferUsages::VERTEX});
        drop(v);
        let mut i=Vec::with_capacity(isize);
        for face in mesh.triangles(){for index in face{i.extend_from_slice(&index.to_ne_bytes());}}
        let indices=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Novalab triangle indices"),contents:&i,usage:wgpu::BufferUsages::INDEX});
        self.mesh=Some(Buffers{source:Arc::downgrade(mesh),vertices,indices,count:(mesh.triangles().len()*3) as u32});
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
        let scale=viewport.scale_factor() as f32;
        let (w,h)=(bounds.width*scale,bounds.height*scale);
        let center_x=(bounds.x*scale+w*0.5)/size.width as f32*2.0-1.0;
        let center_y=1.0-(bounds.y*scale+h*0.5)/size.height as f32*2.0;
        let span=w.min(h).max(1.0)*1.5*self.camera.zoom;
        let c=self.camera;
        let values=[c.yaw.cos(),c.yaw.sin(),c.pitch.cos(),c.pitch.sin(),
            center_x+2.0*c.pan[0]*w/size.width as f32,center_y-2.0*c.pan[1]*h/size.height as f32,
            span/size.width as f32,span/size.height as f32,0.0,0.0,0.0,0.0];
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
        pass.set_pipeline(&gpu.pipeline);pass.set_bind_group(0,&gpu.group,&[]);
        pass.set_vertex_buffer(0,mesh.vertices.slice(..));pass.set_index_buffer(mesh.indices.slice(..),wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..mesh.count,0,0..1);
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
    #[test]fn mouse_convention_matches_lab(){
        assert!(!pans(mouse::Button::Right));
        assert!(pans(mouse::Button::Left));
        assert!(pans(mouse::Button::Middle));
    }
    #[test]fn uniform_bytes_match_wgsl_layout(){
        let values=[1.0f32,0.0,1.0,0.0,0.0,0.0,0.5,0.5,0.0,0.0,0.0,0.0];
        let bytes=floats(&values);
        assert_eq!(bytes.len(),48);
        assert_eq!(&bytes[..4],&1.0f32.to_ne_bytes());
        assert_eq!(&bytes[24..28],&0.5f32.to_ne_bytes());
    }
}
