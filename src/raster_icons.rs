//! Rasterize original vector artwork before passing it to Iced.
//! Avoids the tiny-skia SVG widget's device-coordinate placement path.
use iced::widget::image::Handle;
use std::collections::HashMap;
use std::sync::{Mutex,OnceLock};
type Key=(String,u32,u32);
static CACHE:OnceLock<Mutex<HashMap<Key,Handle>>>=OnceLock::new();
fn png(svg:&str,w:u32,h:u32)->Option<Vec<u8>>{
    let tree=resvg::usvg::Tree::from_str(svg,&resvg::usvg::Options::default()).ok()?;
    let mut pixmap=resvg::tiny_skia::Pixmap::new(w,h)?;
    let size=tree.size();
    let scale=(w as f32/size.width()).min(h as f32/size.height());
    let transform=resvg::tiny_skia::Transform::from_scale(scale,scale);
    resvg::render(&tree,transform,&mut pixmap.as_mut());
    pixmap.encode_png().ok()
}
pub fn handle(svg:&str,w:u32,h:u32)->Handle{
    let cache=CACHE.get_or_init(||Mutex::new(HashMap::new()));
    let mut cache=cache.lock().unwrap_or_else(|e|e.into_inner());
    let key=(svg.to_owned(),w,h);
    if let Some(h)=cache.get(&key){return h.clone();}
    let result=match png(svg,w,h){Some(bytes)=>Handle::from_bytes(bytes),None=>Handle::from_rgba(1,1,vec![0,0,0,0])};
    if cache.len()>=256{cache.clear();}
    cache.insert(key,result.clone());
    result
}
#[cfg(test)]
mod tests{
    #[test]fn rasterizes_art(){
        let data=super::png("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path d='M4 4L20 20' stroke='black' stroke-width='2'/></svg>",64,64).unwrap();
        assert_eq!(&data[..8],b"\x89PNG\r\n\x1a\n");
    }
}

// Fixed tooth artwork: generate each handle only once, without formatting SVG
// or locking the general icon cache on every prescription redraw.
pub fn tooth(n:u8,active:bool,lower:bool)->Handle{
    if active{return handle(&crate::teeth_art::svg(n,true,lower),80,92);}
    static TEETH:OnceLock<Vec<Handle>>=OnceLock::new();
    let handles=TEETH.get_or_init(||{
        let mut result=Vec::with_capacity(32);
        for lower in [false,true]{for active in [false,true]{for tooth in 1..=8{
            let svg=crate::teeth_art::svg(tooth,active,lower);
            result.push(handle(&svg,80,92));
        }}}
        result
    });
    let i=(lower as usize)*16+(active as usize)*8+(n%10).clamp(1,8) as usize-1;
    handles[i].clone()
}
