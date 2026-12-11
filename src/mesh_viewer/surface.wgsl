// View-space lighting, depth testing and orthographic CAD-style projection.
struct Camera { rotation: vec4<f32>, screen: vec4<f32>, reserved: vec4<f32> };
@group(0) @binding(0) var<uniform> camera: Camera;
struct Varying { @builtin(position) position: vec4<f32>, @location(0) view_position: vec3<f32> };
@vertex fn vs_main(@location(0) p: vec3<f32>) -> Varying {
    let r = camera.rotation;
    let u = p.x*r.x - p.z*r.y;
    let d = p.x*r.y + p.z*r.x;
    let v = p.y*r.z - d*r.w;
    let z = p.y*r.w + d*r.z;
    var out: Varying;
    out.view_position = vec3<f32>(u,v,z);
    out.position = vec4<f32>(camera.screen.xy + vec2<f32>(u,v)*camera.screen.zw, 0.5-z*0.45, 1.0);
    return out;
}
@fragment fn fs_main(input: Varying) -> @location(0) vec4<f32> {
    let normal = cross(dpdx(input.view_position), dpdy(input.view_position));
    let n = normal / max(length(normal), 0.00000001);
    let toward_view = select(-n,n,n.z >= 0.0);
    let light = normalize(vec3<f32>(-0.4,0.6,1.0));
    let diffuse = max(dot(toward_view,light),0.0);
    let rim = pow(1.0 - clamp(toward_view.z,0.0,1.0),2.0);
    let ivory = vec3<f32>(0.87,0.83,0.74);
    return vec4<f32>(ivory*(0.30+0.65*diffuse)+vec3<f32>(0.07*rim),1.0);
}
