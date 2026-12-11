//! Original restoration category pictograms, not patient anatomy.
use iced::{Element,widget::image};
use crate::Message;
const FALLBACK:&str="M8 6H32V34H8ZM14 20H26M20 14V26";
fn glyph(kind:&str)->&'static str{
    match kind.trim(){
        "Couronne"=>"M8 9Q14 2 20 7Q26 2 32 9L29 24Q20 28 11 24ZM11 24Q20 20 29 24",
        "Bridge"=>"M3 11Q8 5 14 10L14 25Q8 29 3 25ZM14 10Q20 5 26 10L26 25Q20 28 14 25ZM26 10Q32 5 37 11L37 25Q32 29 26 25Z",
        "Facette"=>"M12 5Q20 2 28 5L30 26Q20 33 10 26ZM15 8L13 24Q20 28 27 24",
        "Inlay / Onlay"=>"M6 9Q12 3 20 7Q28 3 34 9L34 29Q27 35 20 31Q13 35 6 29ZM15 10L15 17L10 20L20 26L30 20L25 17V10",
        "Overlay"=>"M6 9Q12 3 20 7Q28 3 34 9L34 29Q27 35 20 31Q13 35 6 29ZM6 13Q13 8 20 14Q27 8 34 13M20 14V27M13 20L20 23L27 20",
        "Couronne sur implant"=>"M10 4Q15 1 20 4Q25 1 30 4L28 16H12ZM16 16V35L20 38L24 35V16M13 21H27M13 26H27M13 31H27",
        "Bridge sur implants"=>"M3 5Q9 1 14 5L14 18H3ZM14 5Q20 1 26 5V18H14ZM26 5Q32 1 37 5V18H26ZM6 18V34L9 37L12 34V18M28 18V34L31 37L34 34V18M4 23H14M4 29H14M26 23H36M26 29H36",
        "Pilier implantaire"=>"M15 5H25L28 16H12ZM16 16V34L20 37L24 34V16M13 21H27M13 26H27M13 31H27M17 5V2H23V5",
        "Prothèse amovible partielle"=>"M5 30V17Q5 3 20 3Q35 3 35 17V30H29V17Q29 9 20 9Q11 9 11 17V30ZM5 20H11M29 20H35M11 13L16 8M29 13L24 8M5 25H11",
        "Prothèse amovible complète"=>"M3 30V18Q3 3 20 3Q37 3 37 18V30Q20 38 3 30ZM10 26V18Q10 10 20 10Q30 10 30 18V26ZM3 20H10M5 11L12 15M13 4L16 11M20 3V10M27 4L24 11M35 11L28 15M30 20H37M20 26V34",
        "Prothèse provisoire"=>"M8 9Q14 2 20 7Q26 2 32 9L29 24H11ZM11 24Q20 20 29 24M20 27V37M15 32H25",
        "Gouttière"=>"M4 33V19Q4 4 20 4Q36 4 36 19V33H28V19Q28 12 20 12Q12 12 12 19V33ZM8 29V19Q8 8 20 8Q32 8 32 19V29",
        _=>FALLBACK
    }
}
pub(crate) fn icon(kind:&str,dark:bool,size:u16)->Element<'static,Message>{
    // Rasterize once at high resolution, then reuse the existing image cache.
    let path=glyph(kind);
    let color=crate::ui::theme::art_color(dark);
    let svg=format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 40 40'><path d='{path}' fill='{color}' fill-opacity='0.07' stroke='{color}' stroke-width='1.7' stroke-linecap='round' stroke-linejoin='round'/></svg>");
    image(crate::raster_icons::handle(&svg,192,192)).width(u32::from(size)).height(u32::from(size)).into()
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn catalogue_has_distinct_pictograms(){
        let mut unique=std::collections::BTreeSet::new();
        for kind in crate::dental_catalogue::TYPES.iter().filter(|k|**k!="Autre"){
            assert_ne!(glyph(kind),FALLBACK);
            assert!(unique.insert(glyph(kind)));
        }
        assert_eq!(unique.len(),12);
        assert_eq!(glyph("Custom"),FALLBACK);
    }
}
