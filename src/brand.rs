//! One geometric master for the Novalab Workflow Matrix identity.
//! Pure Rust so build.rs and the standalone installer icon generator share it.
#[derive(Clone,Copy)]
struct Segment(f32,f32,f32,f32);
const LINES:&[Segment]=&[
    Segment(5.,5.,19.,5.),Segment(19.,5.,19.,19.),Segment(19.,19.,5.,19.),Segment(5.,19.,5.,5.),
    Segment(29.,5.,43.,5.),Segment(43.,5.,43.,19.),Segment(43.,19.,29.,19.),Segment(29.,19.,29.,5.),
    Segment(5.,29.,19.,29.),Segment(19.,29.,19.,43.),Segment(19.,43.,5.,43.),Segment(5.,43.,5.,29.),
    Segment(29.,29.,43.,29.),Segment(43.,29.,43.,43.),Segment(43.,43.,29.,43.),Segment(29.,43.,29.,29.),
    Segment(19.,12.,29.,12.),Segment(12.,19.,12.,29.),Segment(36.,19.,36.,29.),Segment(19.,36.,29.,36.),
    Segment(32.,10.,36.,8.),Segment(36.,8.,40.,10.),Segment(40.,10.,38.,16.),Segment(38.,16.,34.,16.),Segment(34.,16.,32.,10.),
    Segment(9.,36.,11.,38.),Segment(11.,38.,15.,33.),
];
fn distance_sq(x:f32,y:f32,s:Segment)->f32{
    let Segment(a,b,c,d)=s;
    let dx=c-a;let dy=d-b;
    let t=(((x-a)*dx+(y-b)*dy)/(dx*dx+dy*dy)).clamp(0.,1.);
    (x-a-t*dx).powi(2)+(y-b-t*dy).powi(2)
}
fn stroke(size:u32)->f32{if size<=32{2.8}else{2.0}}
fn colors(dark:bool)->([u8;3],[u8;3],[u8;3]){
    if dark{([38,56,74],[177,228,220],[64,83,103])}
    else{([255,255,255],[24,122,105],[210,220,226])}
}
fn inside(x:f32,y:f32,inset:f32,radius:f32)->bool{
    let half=28.-inset-radius;
    let dx=((x-28.).abs()-half).max(0.);
    let dy=((y-28.).abs()-half).max(0.);
    dx*dx+dy*dy<=radius*radius
}
/// Universal Windows icon; stable regardless of the shell theme.
pub fn rgba(size:u32)->Vec<u8>{rgba_theme(size,true)}
pub fn rgba_theme(size:u32,dark:bool)->Vec<u8>{
    if size==0{return Vec::new();}
    let (bg,ink,border)=colors(dark);
    let radius=stroke(size)/2.;
    let samples=4u32;
    let mut pixels=Vec::with_capacity((size*size*4) as usize);
    for y in 0..size{for x in 0..size{
        let mut sum=[0u32;3];let mut covered=0u32;
        for sy in 0..samples{for sx in 0..samples{
            let u=(x as f32+(sx as f32+0.5)/samples as f32)*56./size as f32;
            let v=(y as f32+(sy as f32+0.5)/samples as f32)*56./size as f32;
            if !inside(u,v,1.,11.){continue;}
            let px=(u-6.4)/0.9;let py=(v-6.4)/0.9;
            let color=if LINES.iter().any(|s|distance_sq(px,py,*s)<=radius*radius){ink}
                else if !inside(u,v,1.65,10.35){border}else{bg};
            for i in 0..3{sum[i]+=u32::from(color[i]);}covered+=1;
        }}
        if covered==0{pixels.extend_from_slice(&[0,0,0,0]);}
        else{pixels.extend_from_slice(&[(sum[0]/covered) as u8,(sum[1]/covered) as u8,(sum[2]/covered) as u8,((covered*255+8)/16) as u8]);}
    }}
    pixels
}
/// SVG uses exactly the same line geometry as the Windows raster icon.
#[allow(dead_code)]
pub fn svg(dark:bool)->String{
    use std::fmt::Write;
    let (bg,ink,border)=colors(dark);
    let hex=|c:[u8;3]|format!("#{:02x}{:02x}{:02x}",c[0],c[1],c[2]);
    let mut path=String::new();
    for &Segment(a,b,c,d) in LINES{let _=write!(path,"M{a} {b}L{c} {d}");}
    format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 56 56'><rect x='1' y='1' width='54' height='54' rx='11' fill='{}' stroke='{}' stroke-width='0.6'/><g transform='translate(6.4 6.4) scale(.9)'><path d='{path}' fill='none' stroke='{}' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'/></g></svg>",hex(bg),hex(border),hex(ink))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn both_variants_and_all_shell_sizes(){
        for n in [16,24,32,48,64,128,256]{
            let dark=rgba_theme(n,true);let light=rgba_theme(n,false);
            assert_eq!(dark.len(),(n*n*4) as usize);assert_eq!(dark.len(),light.len());assert_ne!(dark,light);
            assert_eq!(dark[3],0);assert!(dark.chunks_exact(4).any(|p|p==[177,228,220,255]));
            assert!(light.chunks_exact(4).any(|p|p==[24,122,105,255]));
        }
        assert!(svg(true).contains("#b1e4dc"));assert!(svg(false).contains("#187a69"));
    }
}

/// Independent NovaViewer identity: isometric cube with a dental crown.
/// Pure Rust, no image or GUI dependency, same master for the Windows icon.
pub fn viewer_rgba(size:u32)->Vec<u8>{
    let lines=[
        Segment(24.,5.,44.,16.),Segment(44.,16.,44.,36.),Segment(44.,36.,24.,47.),
        Segment(24.,47.,4.,36.),Segment(4.,36.,4.,16.),Segment(4.,16.,24.,5.),
        Segment(4.,16.,24.,27.),Segment(24.,27.,44.,16.),Segment(24.,27.,24.,47.),
        Segment(14.,12.,18.,10.),Segment(18.,10.,24.,12.),Segment(24.,12.,30.,10.),
        Segment(30.,10.,34.,12.),Segment(34.,12.,33.,18.),Segment(33.,18.,28.,21.),
        Segment(28.,21.,24.,17.),Segment(24.,17.,20.,21.),Segment(20.,21.,15.,18.),Segment(15.,18.,14.,12.)
    ];
    let mut pixels=Vec::with_capacity((size*size*4) as usize);
    for y in 0..size{for x in 0..size{
        let mut sum=[0u32;3];let mut covered=0u32;
        for sy in 0..4{for sx in 0..4{
            let u=(x as f32+(sx as f32+0.5)/4.)*56./size as f32;
            let v=(y as f32+(sy as f32+0.5)/4.)*56./size as f32;
            if !inside(u,v,1.,11.){continue;}
            let px=(u-6.4)/0.9;let py=(v-5.0)/0.9;
            let color=if lines.iter().any(|&s|distance_sq(px,py,s)<= (stroke(size)*0.55).powi(2)){
                [224u8,251,245]
            }else{[13u8,103,103]};
            for i in 0..3{sum[i]+=u32::from(color[i]);}covered+=1;
        }}
        if covered==0{pixels.extend_from_slice(&[0,0,0,0]);}
        else{pixels.extend_from_slice(&[(sum[0]/covered) as u8,(sum[1]/covered) as u8,(sum[2]/covered) as u8,((covered*255+8)/16) as u8]);}
    }}
    pixels
}
#[test]
fn viewer_identity_is_distinct(){
    for size in [16,32,64,256]{let icon=viewer_rgba(size);assert_eq!(icon.len(),(size*size*4) as usize);assert_ne!(icon,rgba(size));}
}
