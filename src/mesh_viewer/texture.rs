//! Explicit, bounded local image attachment. No automatic OBJ/MTL sidecar access.
use std::{io::{Cursor,Read},path::Path,sync::{Arc,Weak}};
use iced::wgpu;
use wgpu::util::DeviceExt;
use super::Mesh;
pub(crate) const MAX_TEXTURE_TRIANGLES:usize=500_000;
pub(crate) const MAX_INPUT:u64=16*1024*1024;
const MAX_DIM:u32=2048;
#[derive(Debug)]
pub(crate) struct Image{width:u32,height:u32,rgba:Vec<u8>}
impl Image{
    pub(crate) fn read(path:&Path)->Result<Self,String>{
        let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
        if !file.metadata().map_err(|e|e.to_string())?.is_file(){return Err("Choisissez un fichier image.".into());}
        let mut bytes=Vec::new();
        file.take(MAX_INPUT+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
        Self::decode(bytes)
    }
    // HPS texture images store channel order BGR (reference hpsdecode exporter).
    pub(crate) fn decode_hps(bytes:Vec<u8>)->Result<Self,String>{
        let mut image=Self::decode(bytes)?;
        for pixel in image.rgba.chunks_exact_mut(4){pixel.swap(0,2);}
        Ok(image)
    }
    pub(crate) fn decode(bytes:Vec<u8>)->Result<Self,String>{
        if bytes.is_empty()||bytes.len() as u64>MAX_INPUT{return Err("Texture hors limites (16 Mio).".into());}
        let format=::image::guess_format(&bytes).map_err(|_|"Image invalide.")?;
        if !matches!(format,::image::ImageFormat::Png|::image::ImageFormat::Jpeg){return Err("Choisissez une texture PNG ou JPEG.".into());}
        let mut reader=::image::io::Reader::with_format(Cursor::new(bytes),format);
        let mut limits=::image::io::Limits::default();
        limits.max_image_width=Some(MAX_DIM);limits.max_image_height=Some(MAX_DIM);limits.max_alloc=Some(64*1024*1024);
        reader.limits(limits);
        let decoded=reader.decode().map_err(|_|"Texture invalide ou trop grande (2048 pixels maximum).")?.to_rgba8();
        let (width,height)=decoded.dimensions();
        if width==0||height==0||width>MAX_DIM||height>MAX_DIM{return Err("Dimensions de texture hors limites.".into());}
        Ok(Self{width,height,rgba:decoded.into_raw()})
    }
}
pub(crate) const STRIDE:usize=36;
/// Expand only the textured draw stream, not the original indexed geometry.
/// Per-corner UVs preserve seams without corrupting normals or picking.
fn vertices(mesh:&Mesh,base:&[u8])->Option<Vec<u8>>{
    let uv=mesh.uv()?;
    if mesh.triangles().len()>MAX_TEXTURE_TRIANGLES||!mesh.members.is_empty(){return None;}
    let mut result=Vec::new();
    result.try_reserve_exact(uv.len()*3*STRIDE).ok()?;
    for (triangle,coords) in mesh.triangles().iter().zip(uv){
        for (&i,coord) in triangle.iter().zip(coords){
            let start=i as usize*28;
            result.extend_from_slice(base.get(start..start+28)?);
            for v in coord{result.extend_from_slice(&v.to_ne_bytes());}
        }
    }
    Some(result)
}
pub(crate) struct Pipeline{layout:wgpu::BindGroupLayout,pub opaque:wgpu::RenderPipeline,pub transparent:wgpu::RenderPipeline}
impl Pipeline{
    pub(crate) fn new(device:&wgpu::Device,format:wgpu::TextureFormat,camera:&wgpu::BindGroupLayout)->Self{
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{
            label:Some("NovaViewer optional texture"),
            entries:&[
                wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None},
                wgpu::BindGroupLayoutEntry{binding:1,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),count:None}
            ]});
        let pipeline_layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("NovaViewer texture layout"),bind_group_layouts:&[camera,&layout],push_constant_ranges:&[]});
        let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("NovaViewer texture shader"),source:wgpu::ShaderSource::Wgsl(include_str!("surface.wgsl").into())});
        let make=|transparent:bool|device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{
            label:Some("NovaViewer textured surface"),layout:Some(&pipeline_layout),
            vertex:wgpu::VertexState{module:&shader,entry_point:Some("vs_texture"),compilation_options:Default::default(),buffers:&[wgpu::VertexBufferLayout{
                array_stride:STRIDE as u64,step_mode:wgpu::VertexStepMode::Vertex,attributes:&[
                    wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x3,offset:0,shader_location:0},
                    wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x3,offset:12,shader_location:1},
                    wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x2,offset:28,shader_location:3}
                ]}]},
            primitive:wgpu::PrimitiveState{topology:wgpu::PrimitiveTopology::TriangleList,cull_mode:None,..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:!transparent,depth_compare:wgpu::CompareFunction::LessEqual,stencil:Default::default(),bias:Default::default()}),
            multisample:wgpu::MultisampleState::default(),
            fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some("fs_texture"),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format,blend:transparent.then_some(wgpu::BlendState::ALPHA_BLENDING),write_mask:wgpu::ColorWrites::ALL})]}),multiview:None,cache:None
        });
        Self{opaque:make(false),transparent:make(true),layout}
    }
}
pub(crate) struct Buffers{source:Weak<Image>,pub vertices:wgpu::Buffer,pub group:wgpu::BindGroup,pub count:u32}
impl Buffers{
    pub(crate) fn matches(&self,image:&Arc<Image>)->bool{self.source.upgrade().is_some_and(|v|Arc::ptr_eq(&v,image))}
    pub(crate) fn alive(&self)->bool{self.source.strong_count()>0}
    pub(crate) fn new(device:&wgpu::Device,queue:&wgpu::Queue,pipeline:&Pipeline,mesh:&Mesh,base:&[u8],image:&Arc<Image>)->Option<Self>{
        if image.width.max(image.height)>device.limits().max_texture_dimension_2d{return None;}
        let data=vertices(mesh,base)?;
        if data.len() as u64>device.limits().max_buffer_size{return None;}
        let count=(data.len()/STRIDE) as u32;
        let vertices=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("NovaViewer UV corners"),contents:&data,usage:wgpu::BufferUsages::VERTEX});
        drop(data);
        let size=wgpu::Extent3d{width:image.width,height:image.height,depth_or_array_layers:1};
        let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("NovaViewer selected scan image"),size,mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba8Unorm,usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST,view_formats:&[]});
        queue.write_texture(wgpu::TexelCopyTextureInfo{texture:&texture,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},
            &image.rgba,wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(image.width*4),rows_per_image:Some(image.height)},size);
        let view=texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("NovaViewer texture filtering"),address_mode_u:wgpu::AddressMode::Repeat,address_mode_v:wgpu::AddressMode::Repeat,mag_filter:wgpu::FilterMode::Linear,min_filter:wgpu::FilterMode::Linear,..Default::default()});
        let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("NovaViewer image group"),layout:&pipeline.layout,entries:&[
            wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(&view)},
            wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::Sampler(&sampler)}
        ]});
        Some(Self{source:Arc::downgrade(image),vertices,group,count})
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn per_corner_uv_stream_preserves_seams(){
        let mesh=Mesh::new(vec![[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]],vec![[0,1,2],[0,2,1]]).unwrap()
            .with_uv(vec![[[0.,0.],[1.,0.],[0.,1.]],[[0.5,0.5],[0.,1.],[1.,0.]]]).unwrap();
        let base=vec![0u8;84];let stream=vertices(&mesh,&base).unwrap();
        assert_eq!(stream.len(),6*STRIDE);
        assert_eq!(f32::from_ne_bytes(stream[3*STRIDE+28..3*STRIDE+32].try_into().unwrap()),0.5);
    }
    #[test]fn invalid_image_and_oversize_are_refused(){
        assert!(Image::decode(vec![]).is_err());
        assert!(Image::decode(vec![0;10]).is_err());
        assert!(Image::decode(vec![0;(MAX_INPUT+1) as usize]).is_err());
    }
}
