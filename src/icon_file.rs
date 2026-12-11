use crate::brand;
pub fn ico()->Vec<u8>{encode(brand::rgba)}
pub fn viewer_ico()->Vec<u8>{encode(brand::viewer_rgba)}
fn encode(render:fn(u32)->Vec<u8>)->Vec<u8>{
    let sizes=[16u32,24,32,48,64,128,256];
    let mut ico=vec![0,0,1,0,sizes.len() as u8,0];
    let mut payload=Vec::new();
    for size in sizes {
        let rgba=render(size);
        let mask_stride=((size+31)/32)*4;
        let image_len=size*size*4;
        let len=40+image_len+mask_stride*size;
        ico.extend_from_slice(&[size as u8,size as u8,0,0,1,0,32,0]);
        ico.extend_from_slice(&len.to_le_bytes());
        ico.extend_from_slice(&((6+16*sizes.len()+payload.len()) as u32).to_le_bytes());
        for v in [40,size,size*2]{payload.extend_from_slice(&v.to_le_bytes());}
        payload.extend_from_slice(&[1,0,32,0]);
        for v in [0u32,image_len,0,0,0,0]{payload.extend_from_slice(&v.to_le_bytes());}
        for y in (0..size).rev(){for x in 0..size{
            let i=((y*size+x)*4) as usize;
            payload.extend_from_slice(&[rgba[i+2],rgba[i+1],rgba[i],rgba[i+3]]);
        }}
        for y in (0..size).rev(){for byte in 0..mask_stride{
            let mut mask=0u8;
            for bit in 0..8{let x=byte*8+bit;if x<size&&rgba[((y*size+x)*4+3) as usize]==0{mask|=128>>bit;}}
            payload.push(mask);
        }}
    }
    ico.extend(payload);
    ico
}
