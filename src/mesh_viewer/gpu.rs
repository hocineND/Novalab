//! Native, on-demand Iced 0.14 / wgpu 27 surface viewer.
//! A shared indexed buffer with independently styled draw ranges; uploaded only on geometry change.
//! No external GPU device, recurring frame timer, or changes to source geometry.
use std::sync::{Arc,Weak};
use iced::{mouse,Point,Rectangle};
use iced::wgpu;
use iced::widget::shader::{self,Viewport};
use wgpu::util::DeviceExt;
use super::{Mesh,scene::{ModelStyle,MAX_MODELS}};

#[derive(Debug,Clone,Copy)]
pub(crate) struct Camera {pub yaw:f32,pub pitch:f32,pub zoom:f32,pub pan:[f32;2]}
impl Default for Camera {
    fn default()->Self {Self{yaw:0.65,pitch:0.38,zoom:1.0,pan:[0.0,0.0]}}
}
impl Camera {
    pub(crate) fn drag(&mut self,dx:f32,dy:f32,pan:bool){
        if !dx.is_finite()||!dy.is_finite(){return;}
        if pan{
            self.pan[0]=(self.pan[0]+dx*0.002).clamp(-1.5,1.5);
            self.pan[1]=(self.pan[1]+dy*0.002).clamp(-1.5,1.5);
        }else{
            self.yaw=(self.yaw+dx*0.008).rem_euclid(std::f32::consts::TAU);
            self.pitch=(self.pitch+dy*0.008).rem_euclid(std::f32::consts::TAU);
        }
    }
    pub(crate) fn gesture(&mut self,dx:f32,dy:f32,ratio:f32,pan:bool){
        if !dx.is_finite()||!dy.is_finite()||!ratio.is_finite(){return;}
        self.drag(dx,dy,pan);
        if pan{self.zoom=(self.zoom*ratio.clamp(0.5,2.0)).clamp(0.25,8.0);}
    }
    pub(crate) fn wheel(&mut self,steps:f32){
        if steps.is_finite(){self.zoom=(self.zoom*1.12f32.powf(steps)).clamp(0.25,8.0);}
    }
    pub(crate) fn orient(&mut self,name:&str){
        if let Some((yaw,pitch))=orientation(name){self.yaw=yaw;self.pitch=pitch;self.pan=[0.0,0.0];}
    }
}
/// Host-neutral widget events. The dossier adapts these to its permission-checked
/// messages; the local utility consumes them without a database or account.
#[derive(Debug,Clone,Copy)]
pub(crate) enum ViewerEvent{
    Drag(Option<i64>,i64,f32,f32,bool),
    Gesture(Option<i64>,i64,f32,f32,f32,bool),
    Wheel(Option<i64>,i64,f32),
    Pick(Option<i64>,i64,Option<super::measurement::Hit>),
    ToggleExpanded,
    Reset,
}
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
#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
pub(crate) enum Projection{#[default] Orthographic,Perspective}
impl std::fmt::Display for Projection{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{
        f.write_str(match self{Self::Orthographic=>"Orthographique",Self::Perspective=>"Perspective"})
    }
}
pub(crate) struct ModelView {pub mesh:Arc<Mesh>,pub camera:Camera,pub owner:Option<i64>,pub asset:i64,pub expanded:bool,pub mode:DisplayMode,pub styles:Vec<ModelStyle>,pub projection:Projection,pub section:super::section::Section,pub measurement:super::measurement::Measurement,pub inspection:super::inspection::Options,pub texture:Option<Arc<super::texture::Image>>}
#[derive(Default)]
pub(crate) struct Input {drag:Option<(mouse::Button,Point)>,model:Option<(Option<i64>,i64)>,touches:Vec<(iced::touch::Finger,Point)>}
#[derive(Debug,Clone,Copy)]
struct Gesture{dx:f32,dy:f32,ratio:f32,pan:bool}
fn gesture(before:&[Point],after:&[Point])->Option<Gesture>{
    if before.len()!=after.len(){return None;}
    if !before.iter().chain(after).all(|p|p.x.is_finite()&&p.y.is_finite()){return None;}
    match (before,after){
        ([a],[b])=>Some(Gesture{dx:(b.x-a.x).clamp(-100.0,100.0),dy:(b.y-a.y).clamp(-100.0,100.0),ratio:1.0,pan:false}),
        ([a,b],[c,d])=>{
            let old=(a.x-b.x).hypot(a.y-b.y);let new=(c.x-d.x).hypot(c.y-d.y);
            let ratio=if old>=8.0&&new>=8.0{(new/old).clamp(0.5,2.0)}else{1.0};
            Some(Gesture{dx:((c.x+d.x-a.x-b.x)*0.5).clamp(-100.0,100.0),
                dy:((c.y+d.y-a.y-b.y)*0.5).clamp(-100.0,100.0),ratio,pan:true})
        },
        _=>None,
    }
}

impl shader::Program<ViewerEvent> for ModelView{
    type State=Input;
    type Primitive=Surface;
    fn update(&self,s:&mut Input,event:&iced::Event,bounds:Rectangle,cursor:mouse::Cursor)->Option<shader::Action<ViewerEvent>>{
        use mouse::{Button,Event,ScrollDelta};
        let model=(self.owner,self.asset);
        if s.model!=Some(model){s.model=Some(model);s.drag=None;s.touches.clear();}
        let over=cursor.is_over(bounds);
        match event.clone(){
            iced::Event::Window(iced::window::Event::Unfocused)=>{
                s.drag=None;s.touches.clear();
            },
            iced::Event::Touch(iced::touch::Event::FingerPressed{id,position})=>{
                if bounds.contains(position)&&s.touches.len()<2&&!s.touches.iter().any(|(finger,_)|*finger==id){
                    s.drag=None;s.touches.push((id,position));return Some(shader::Action::capture());
                }
            },
            iced::Event::Touch(iced::touch::Event::FingerMoved{id,position})=>{
                if let Some(i)=s.touches.iter().position(|(finger,_)|*finger==id){
                    let before:Vec<_>=s.touches.iter().map(|(_,p)|*p).collect();
                    s.touches[i].1=position;
                    let after:Vec<_>=s.touches.iter().map(|(_,p)|*p).collect();
                    if let Some(g)=gesture(&before,&after){
                        let (dx,dy)=self.inspection.rotation.restrict(g.dx,g.dy,g.pan);
                        return Some(shader::Action::publish(ViewerEvent::Gesture(self.owner,self.asset,dx,dy,g.ratio,g.pan)).and_capture());
                    }
                    return Some(shader::Action::capture());
                }
            },
            iced::Event::Touch(iced::touch::Event::FingerLifted{id,..}|iced::touch::Event::FingerLost{id,..})=>{
                if let Some(i)=s.touches.iter().position(|(finger,_)|*finger==id){s.touches.remove(i);return Some(shader::Action::capture());}
            },
            iced::Event::Mouse(_) if !s.touches.is_empty()=>return Some(shader::Action::capture()),
            iced::Event::Mouse(Event::ButtonPressed(Button::Left)) if over&&self.measurement.enabled&&self.mode!=DisplayMode::Wireframe&&self.mesh.members.is_empty()&&self.styles.first().copied().unwrap_or_default().uniform()[3]>=1.0=>{
                s.drag=None;
                if let Some(p)=cursor.position(){
                    let hit=super::measurement::pick(&self.mesh,self.camera,self.projection,self.section,bounds,p,self.inspection.backfaces);
                    return Some(shader::Action::publish(ViewerEvent::Pick(self.owner,self.asset,hit)).and_capture());
                }
            },
            iced::Event::Mouse(Event::ButtonPressed(button @ (Button::Left|Button::Right|Button::Middle))) if over=>{
                if let Some(p)=cursor.position(){s.drag=Some((button,p));return Some(shader::Action::capture());}
            },
            iced::Event::Mouse(Event::ButtonReleased(button))=>{
                if s.drag.is_some_and(|(b,_)|b==button){s.drag=None;return Some(shader::Action::capture());}
            },
            iced::Event::Mouse(Event::CursorLeft)=>{s.drag=None;},
            iced::Event::Mouse(Event::CursorMoved{position})=>{
                if let Some((button,last))=s.drag{
                    s.drag=Some((button,position));
                    let dx=(position.x-last.x).clamp(-100.0,100.0);
                    let dy=(position.y-last.y).clamp(-100.0,100.0);
                    let (dx,dy)=self.inspection.rotation.restrict(dx,dy,pans(button));
                    if dx.is_finite()&&dy.is_finite(){return Some(shader::Action::publish(ViewerEvent::Drag(self.owner,self.asset,dx,dy,pans(button))).and_capture());}
                }
            },
            iced::Event::Mouse(Event::WheelScrolled{delta}) if over=>{
                let steps=match delta{ScrollDelta::Lines{y,..}=>y,ScrollDelta::Pixels{y,..}=>y/40.0};
                if steps.is_finite()&&steps!=0.0{return Some(shader::Action::publish(ViewerEvent::Wheel(self.owner,self.asset,steps.clamp(-5.0,5.0))).and_capture());}
            },
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed{key,modifiers,..}) if over&&!modifiers.control()&&!modifiers.alt()&&!modifiers.logo()=>{
                use iced::keyboard::{Key,key::Named};
                if matches!(&key,Key::Named(Named::Escape))&&self.expanded{return Some(shader::Action::publish(ViewerEvent::ToggleExpanded).and_capture());}
                if matches!(&key,Key::Named(Named::Home))||matches!(&key,Key::Character(c) if c.eq_ignore_ascii_case("f")){return Some(shader::Action::publish(ViewerEvent::Reset).and_capture());}
            },
            _=>{}
        }
        None
    }
    fn draw(&self,_:&Input,_:mouse::Cursor,_:Rectangle)->Surface{
        Surface{mesh:Arc::clone(&self.mesh),camera:self.camera,mode:self.mode,styles:self.styles.clone(),projection:self.projection,section:self.section,markers:self.measurement.markers(self.camera.zoom),inspection:self.inspection,texture:self.texture.clone()}
    }
    fn mouse_interaction(&self,s:&Input,bounds:Rectangle,cursor:mouse::Cursor)->mouse::Interaction{
        if s.drag.is_some(){mouse::Interaction::Grabbing}else if cursor.is_over(bounds)&&self.measurement.enabled{mouse::Interaction::Crosshair}else if cursor.is_over(bounds){mouse::Interaction::Grab}else{mouse::Interaction::default()}
    }
}
#[derive(Debug)]
pub(crate) struct Surface{mesh:Arc<Mesh>,camera:Camera,mode:DisplayMode,styles:Vec<ModelStyle>,projection:Projection,section:super::section::Section,markers:[[f32;4];2],inspection:super::inspection::Options,texture:Option<Arc<super::texture::Image>>}
struct Buffers{source:Weak<Mesh>,vertices:wgpu::Buffer,indices:wgpu::Buffer,count:u32,edges:Option<wgpu::Buffer>,guides:Option<wgpu::Buffer>,curves:Option<wgpu::Buffer>,texture:Option<super::texture::Buffers>}
pub(crate) struct Gpu{
    pipeline:wgpu::RenderPipeline,guides:wgpu::RenderPipeline,curves:wgpu::RenderPipeline,transparent:wgpu::RenderPipeline,wire:wgpu::RenderPipeline,wire_transparent:wgpu::RenderPipeline,uniform:wgpu::Buffer,group:wgpu::BindGroup,
    depth:Option<([u32;2],wgpu::TextureView)>,mesh:Option<Buffers>,
    camera_layout:wgpu::BindGroupLayout,format:wgpu::TextureFormat,texture_pipeline:Option<super::texture::Pipeline>,
}
fn floats(values:&[f32])->Vec<u8>{values.iter().flat_map(|v|v.to_ne_bytes()).collect()}
const STRIDE:usize=28;
const CAMERA_BYTES:u64=(96+MAX_MODELS*16) as u64;
#[derive(Debug,Clone,Copy)]
struct Draw{index:u32,first:u32,end:u32,alpha:f32,depth:f32}
fn draw_ranges(mesh:&Mesh,camera:Camera,styles:&[ModelStyle])->Vec<Draw>{
    if mesh.members.is_empty(){
        let alpha=styles.first().copied().unwrap_or_default().uniform()[3];
        return if alpha>0.0{vec![Draw{index:0,first:0,end:(mesh.triangles().len()*3) as u32,alpha,depth:0.0}]}else{Vec::new()};
    }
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
            vertex:wgpu::VertexState{module:&shader,entry_point:Some(if fragment=="fs_guides"{"vs_guides"}else{"vs_main"}),compilation_options:Default::default(),buffers:&[wgpu::VertexBufferLayout{array_stride:STRIDE as u64,step_mode:wgpu::VertexStepMode::Vertex,attributes:&[
                wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x3,offset:0,shader_location:0},
                wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x3,offset:12,shader_location:1},
                wgpu::VertexAttribute{format:wgpu::VertexFormat::Unorm8x4,offset:24,shader_location:2}
            ]}]},
            primitive:wgpu::PrimitiveState{topology,cull_mode:None,..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:!translucent&&fragment!="fs_guides",depth_compare:if fragment=="fs_guides"{wgpu::CompareFunction::Always}else{wgpu::CompareFunction::LessEqual},stencil:Default::default(),bias:Default::default()}),
            multisample:wgpu::MultisampleState::default(),
            fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some(fragment),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format,blend:translucent.then_some(wgpu::BlendState::ALPHA_BLENDING),write_mask:wgpu::ColorWrites::ALL})]}),multiview:None,cache:None
        });
        let pipeline=make_pipeline(wgpu::PrimitiveTopology::TriangleList,"fs_main",false);
        let guides=make_pipeline(wgpu::PrimitiveTopology::LineList,"fs_guides",false);
        let curves=make_pipeline(wgpu::PrimitiveTopology::LineList,"fs_curves",true);
        let transparent=make_pipeline(wgpu::PrimitiveTopology::TriangleList,"fs_main",true);
        let wire=make_pipeline(wgpu::PrimitiveTopology::LineList,"fs_wire",false);
        let wire_transparent=make_pipeline(wgpu::PrimitiveTopology::LineList,"fs_wire",true);
        Self{pipeline,guides,curves,transparent,wire,wire_transparent,uniform,group,depth:None,mesh:None,camera_layout:bindings,format,texture_pipeline:None}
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
        self.mesh=Some(Buffers{source:Arc::downgrade(mesh),vertices,indices,count:(mesh.triangles().len()*3) as u32,edges:None,guides:None,curves:None,texture:None});
    }
    fn resize(&mut self,device:&wgpu::Device,size:[u32;2]){
        if self.depth.as_ref().is_some_and(|(old,_)|*old==size){return;}
        let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("Novalab depth buffer"),size:wgpu::Extent3d{width:size[0],height:size[1],depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Depth32Float,usage:wgpu::TextureUsages::RENDER_ATTACHMENT,view_formats:&[]});
        self.depth=Some((size,texture.create_view(&wgpu::TextureViewDescriptor::default())));
    }
}
impl shader::Pipeline for Gpu{
    fn new(device:&wgpu::Device,_queue:&wgpu::Queue,format:wgpu::TextureFormat)->Self{Gpu::new(device,format)}
    fn trim(&mut self){
        if self.mesh.as_ref().is_some_and(|b|b.source.strong_count()==0){self.mesh=None;self.depth=None;}
    }
}
impl shader::Primitive for Surface{
    type Pipeline=Gpu;
    fn prepare(&self,gpu:&mut Gpu,device:&wgpu::Device,queue:&wgpu::Queue,bounds:&Rectangle,viewport:&Viewport){
        let size=viewport.physical_size();if size.width==0||size.height==0{return;}
        gpu.resize(device,[size.width,size.height]);gpu.upload(device,&self.mesh);
        if let Some(b)=gpu.mesh.as_mut(){
            if b.texture.as_ref().is_some_and(|t|!t.alive()){b.texture=None;}
            if let Some(image)=&self.texture{
                if self.mode!=DisplayMode::Wireframe&&self.mesh.uv().is_some()&&self.mesh.members.is_empty()&&
                    !b.texture.as_ref().is_some_and(|t|t.matches(image)){
                    let format=gpu.format;let camera_layout=&gpu.camera_layout;
                    let pipeline=gpu.texture_pipeline.get_or_insert_with(||super::texture::Pipeline::new(device,format,camera_layout));
                    b.texture=super::texture::Buffers::new(device,queue,pipeline,&self.mesh,&vertex_bytes(&self.mesh),image);
                }
            }
        }
        if self.inspection.curves&&!self.mesh.curves().is_empty(){
            if let Some(b)=gpu.mesh.as_mut(){
                if b.curves.is_none(){
                    let bytes:Vec<u8>=self.mesh.curves().iter().flatten().flat_map(|i|i.to_ne_bytes()).collect();
                    if bytes.len() as u64<=device.limits().max_buffer_size{
                        b.curves=Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Novalab explicit curve indices"),contents:&bytes,usage:wgpu::BufferUsages::INDEX}));
                    }
                }
            }
        }
        if self.inspection.bounds||self.inspection.axes{
            if let Some(b)=gpu.mesh.as_mut(){
                if b.guides.is_none(){b.guides=Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Novalab inspection guides"),contents:&super::inspection::vertices(&self.mesh),usage:wgpu::BufferUsages::VERTEX}));}
            }
        }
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
            span/size.width as f32,span/size.height as f32,if self.mode==DisplayMode::ScanColors{1.0}else{0.0},if self.projection==Projection::Perspective{1.0}else{0.0},if self.inspection.backfaces{1.0}else{0.0},0.0];
        let mut values=values.to_vec();
        values.extend_from_slice(&self.section.uniform());
        for marker in self.markers{values.extend_from_slice(&marker);}
        for index in 0..MAX_MODELS{
            values.extend_from_slice(&self.styles.get(index).copied().unwrap_or_default().uniform());
        }
        queue.write_buffer(&gpu.uniform,0,&floats(&values));
    }
    fn render(&self,gpu:&Gpu,encoder:&mut wgpu::CommandEncoder,target:&wgpu::TextureView,clip:&Rectangle<u32>){
        let (Some((size,depth)),Some(mesh))=(&gpu.depth,&gpu.mesh)else{return;};
        if !mesh.source.upgrade().is_some_and(|m|Arc::ptr_eq(&m,&self.mesh)){return;}
        if clip.width==0||clip.height==0||clip.x.saturating_add(clip.width)>size[0]||clip.y.saturating_add(clip.height)>size[1]{return;}
        let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{
            label:Some("Novalab mesh pass"),color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:target,depth_slice:None,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}})],
            depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment{view:depth,depth_ops:Some(wgpu::Operations{load:wgpu::LoadOp::Clear(1.0),store:wgpu::StoreOp::Discard}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None});
        pass.set_scissor_rect(clip.x,clip.y,clip.width,clip.height);
        pass.set_vertex_buffer(0,mesh.vertices.slice(..));
        let draws=draw_ranges(&self.mesh,self.camera,&self.styles);
        if self.mode==DisplayMode::Wireframe{
            if let Some(edges)=&mesh.edges{
                pass.set_index_buffer(edges.slice(..),wgpu::IndexFormat::Uint32);
                for d in &draws{
                    pass.set_pipeline(if d.alpha<1.0{&gpu.wire_transparent}else{&gpu.wire});pass.set_bind_group(0,&gpu.group,&[]);
                    pass.draw_indexed(d.first*2..d.end*2,0,d.index..d.index+1);
                }
            }
        }else if let (Some(image),Some(texture),Some(pipeline))=(&self.texture,&mesh.texture,&gpu.texture_pipeline){
            if texture.matches(image){
                pass.set_vertex_buffer(0,texture.vertices.slice(..));
                for d in &draws{
                    pass.set_pipeline(if d.alpha<1.0{&pipeline.transparent}else{&pipeline.opaque});
                    pass.set_bind_group(0,&gpu.group,&[]);pass.set_bind_group(1,&texture.group,&[]);
                    pass.draw(0..texture.count,0..1);
                }
                pass.set_vertex_buffer(0,mesh.vertices.slice(..));
            }else{
                pass.set_index_buffer(mesh.indices.slice(..),wgpu::IndexFormat::Uint32);
                for d in &draws{
                    pass.set_pipeline(if d.alpha<1.0{&gpu.transparent}else{&gpu.pipeline});pass.set_bind_group(0,&gpu.group,&[]);
                    pass.draw_indexed(d.first..d.end,0,d.index..d.index+1);
                }
            }
        }else{
            pass.set_index_buffer(mesh.indices.slice(..),wgpu::IndexFormat::Uint32);
            for d in &draws{
                pass.set_pipeline(if d.alpha<1.0{&gpu.transparent}else{&gpu.pipeline});pass.set_bind_group(0,&gpu.group,&[]);
                pass.draw_indexed(d.first..d.end,0,d.index..d.index+1);
            }
        }
        if self.inspection.curves{
            if let Some(curves)=&mesh.curves{
                pass.set_pipeline(&gpu.curves);pass.set_bind_group(0,&gpu.group,&[]);
                pass.set_index_buffer(curves.slice(..),wgpu::IndexFormat::Uint32);
                for d in &draws{
                    let (first,end)=self.mesh.members.get(d.index as usize)
                        .map_or((0,(self.mesh.curves().len()*2) as u32),|m|(m.curve_first,m.curve_end));
                    if first<end{pass.draw_indexed(first..end,0,d.index..d.index+1);}
                }
            }
        }
        if (self.inspection.bounds||self.inspection.axes)&&mesh.guides.is_some(){
            if let Some(guides)=&mesh.guides{
                pass.set_pipeline(&gpu.guides);pass.set_bind_group(0,&gpu.group,&[]);pass.set_vertex_buffer(0,guides.slice(..));
                if self.inspection.bounds{pass.draw(0..super::inspection::BOX_VERTICES,0..1);}
                if self.inspection.axes{pass.draw(super::inspection::BOX_VERTICES..super::inspection::GUIDE_VERTICES,0..1);}
            }
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn shared_camera_controls_are_bounded(){
        let mut c=Camera::default();
        c.drag(10000.0,-10000.0,true);
        assert_eq!(c.pan,[1.5,-1.5]);
        c.gesture(0.0,0.0,100.0,true);
        assert_eq!(c.zoom,2.0);
        c.wheel(100.0);
        assert_eq!(c.zoom,8.0);
        c.orient("Dessus");
        assert_eq!(c.pan,[0.0,0.0]);
        assert_eq!(current_orientation(c.yaw,c.pitch),"Dessus");
        let before=c.zoom;
        c.gesture(0.0,0.0,f32::NAN,true);
        assert_eq!(c.zoom,before);
    }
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
    #[test]fn touch_gesture_orbit_pan_and_pinch(){
        let one=gesture(&[Point::new(10.,20.)],&[Point::new(15.,17.)]).unwrap();
        assert!(!one.pan);assert_eq!((one.dx,one.dy,one.ratio),(5.,-3.,1.));
        let pinch=gesture(&[Point::new(0.,0.),Point::new(20.,0.)],&[Point::new(-5.,3.),Point::new(35.,3.)]).unwrap();
        assert!(pinch.pan);assert_eq!((pinch.dx,pinch.dy,pinch.ratio),(5.,3.,2.));
        assert!(gesture(&[],&[Point::new(0.,0.)]).is_none());
        let near=gesture(&[Point::new(1.,1.),Point::new(2.,2.)],&[Point::new(1.,1.),Point::new(10.,10.)]).unwrap();
        assert_eq!(near.ratio,1.);
    }
    #[test]fn perspective_clip_volume_is_safe_for_normalized_bounds(){
        for z in [-0.8661f32,0.,0.8661]{
            let w=1.0-0.4*z;let depth=0.5-0.45*z;
            assert!(w>0.0&&depth>=0.0&&depth<=w);
        }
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
        assert_eq!(CAMERA_BYTES,224);
    }
    #[test]fn uniform_bytes_match_wgsl_layout(){
        let values=[1.0f32,0.0,1.0,0.0,0.0,0.0,0.5,0.5,0.0,0.0,0.0,0.0];
        let bytes=floats(&values);
        assert_eq!(bytes.len(),48);
        assert_eq!(&bytes[..4],&1.0f32.to_ne_bytes());
        assert_eq!(&bytes[24..28],&0.5f32.to_ne_bytes());
    }
}
