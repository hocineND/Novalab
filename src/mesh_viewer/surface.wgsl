// Native indexed mesh: smooth vertex normals, optional scan colors and line mode.
struct Camera { rotation: vec4<f32>, screen: vec4<f32>, flags: vec4<f32>, section: vec4<f32>, markers: array<vec4<f32>, 2>, styles: array<vec4<f32>, 8> };
@group(0) @binding(0) var<uniform> camera: Camera;
struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) view_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) source_position: vec3<f32>,
};
fn rotate(p:vec3<f32>) -> vec3<f32> {
    let r=camera.rotation;
    let u=p.x*r.x-p.z*r.y;
    let d=p.x*r.y+p.z*r.x;
    return vec3<f32>(u,p.y*r.z-d*r.w,p.y*r.w+d*r.z);
}
@vertex fn vs_main(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) color:vec4<f32>,@builtin(instance_index) member:u32) -> Varying {
    let v=rotate(p);
    var out:Varying;
    out.view_position=v;
    out.source_position=p;
    out.normal=rotate(n);
    let style=camera.styles[min(member,7u)];
    let base=select(vec3<f32>(0.87,0.83,0.74),color.rgb,camera.flags.x>0.5);
    out.color=vec4<f32>(select(base,style.rgb,style.x>=0.0),style.a);
    // A fixed perspective eye distance preserves the center-plane scale.
    // Homogeneous coordinates keep depth testing and clipping consistent.
    let w=select(1.0,1.0-0.4*v.z,camera.flags.y>0.5);
    out.position=vec4<f32>(camera.screen.xy*w+v.xy*camera.screen.zw,0.5-v.z*0.45,w);
    return out;
}
// Fragment-plane clipping adapted from polyscope-rs, MIT.
// See THIRD_PARTY_POLYSCOPE.md for attribution and original shader.
fn clipped(p:vec3<f32>) -> bool {
    return dot(p,camera.section.xyz)-camera.section.w < 0.0;
}
fn shade(input:Varying,front:bool,rgb:vec3<f32>) -> vec4<f32> {
    let face=cross(dpdx(input.view_position),dpdy(input.view_position));
    let raw=select(face,input.normal,length(input.normal)>0.00001);
    let n=raw/max(length(raw),0.00000001);
    let toward_view=select(-n,n,n.z>=0.0);
    let light=normalize(vec3<f32>(-0.4,0.6,1.0));
    let fill=normalize(vec3<f32>(0.6,-0.25,1.0));
    let diffuse=max(dot(toward_view,light),0.0);
    let secondary=max(dot(toward_view,fill),0.0);
    // Evaluate screen derivatives before divergent discard.
    if clipped(input.source_position) || (camera.flags.z<0.5 && !front) { discard; }
    let a=camera.markers[0];
    let b=camera.markers[1];
    if a.w>0.0 && distance(input.source_position,a.xyz)<a.w { return vec4<f32>(0.12,0.82,1.0,1.0); }
    if b.w>0.0 && distance(input.source_position,b.xyz)<b.w { return vec4<f32>(1.0,0.66,0.12,1.0); }
    return vec4<f32>(rgb*(0.38+0.48*diffuse+0.14*secondary),input.color.a);
}
@fragment fn fs_main(input:Varying,@builtin(front_facing) front:bool) -> @location(0) vec4<f32> {
    return shade(input,front,input.color.rgb);
}
@fragment fn fs_wire(input:Varying) -> @location(0) vec4<f32> {
    if clipped(input.source_position) { discard; }
    return vec4<f32>(input.color.rgb,input.color.a);
}

// Fixed-size overlays share projection and camera but not scan colors or clipping.
struct GuideVarying {
    @builtin(position) position:vec4<f32>,
    @location(0) color:vec4<f32>,
};
@vertex fn vs_guides(@location(0) p:vec3<f32>,@location(2) color:vec4<f32>) -> GuideVarying {
    let v=rotate(p);
    let w=select(1.0,1.0-0.4*v.z,camera.flags.y>0.5);
    var out:GuideVarying;
    out.position=vec4<f32>(camera.screen.xy*w+v.xy*camera.screen.zw,0.5-v.z*0.45,w);
    out.color=color;
    return out;
}
@fragment fn fs_guides(input:GuideVarying) -> @location(0) vec4<f32> { return input.color; }

// Explicit model polylines: contrast color, shared clipping and member opacity.
@fragment fn fs_curves(input:Varying) -> @location(0) vec4<f32> {
    if clipped(input.source_position) { discard; }
    return vec4<f32>(1.0,0.68,0.18,input.color.a);
}

// Image texture path uses real UV interpolation and optional tint override.
@group(1) @binding(0) var scan_image:texture_2d<f32>;
@group(1) @binding(1) var scan_sampler:sampler;
struct TextureVarying {
    @builtin(position) position:vec4<f32>,
    @location(0) view_position:vec3<f32>,
    @location(1) normal:vec3<f32>,
    @location(2) source_position:vec3<f32>,
    @location(3) uv:vec2<f32>,
};
@vertex fn vs_texture(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(3) uv:vec2<f32>) -> TextureVarying {
    let v=rotate(p);
    let w=select(1.0,1.0-0.4*v.z,camera.flags.y>0.5);
    var out:TextureVarying;
    out.position=vec4<f32>(camera.screen.xy*w+v.xy*camera.screen.zw,0.5-v.z*0.45,w);
    out.view_position=v;out.normal=rotate(n);out.source_position=p;out.uv=vec2<f32>(uv.x,1.0-uv.y);
    return out;
}
@fragment fn fs_texture(input:TextureVarying,@builtin(front_facing) front:bool) -> @location(0) vec4<f32> {
    let rgb=textureSample(scan_image,scan_sampler,input.uv).rgb;
    let style=camera.styles[0];
    var surface:Varying;
    surface.position=input.position;surface.view_position=input.view_position;surface.normal=input.normal;
    surface.source_position=input.source_position;surface.color=vec4<f32>(select(rgb,style.rgb,style.x>=0.0),style.a);
    return shade(surface,front,surface.color.rgb);
}
