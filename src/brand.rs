// Original geometric Novalab mark: white N on a teal rounded square.
pub fn rgba(size:u32)->Vec<u8>{
    let mut pixels=Vec::with_capacity((size*size*4) as usize);
    for y in 0..size {for x in 0..size{
        let u=(x as f32+0.5)/size as f32;
        let v=(y as f32+0.5)/size as f32;
        let dx=(u-0.5).abs()-0.34;
        let dy=(v-0.5).abs()-0.34;
        let inside=dx.max(0.0).hypot(dy.max(0.0))<=0.13;
        let mark=(0.24..=0.76).contains(&v) && ((0.24..=0.36).contains(&u)||(0.64..=0.76).contains(&u)||((u-(0.30+0.40*(v-0.24)/0.52)).abs()<0.075));
        pixels.extend_from_slice(if !inside{&[0,0,0,0]}else if mark{&[255,255,255,255]}else{&[13,117,127,255]});
    }}
    pixels
}
