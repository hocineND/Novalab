//! Original workflow illustrations. Stage identity and visual progress are separate.
use iced::{Element,widget::image};
use crate::Message;
const GENERIC:&str="M8 6H32V34H8ZM13 14H27M13 20H27M13 26H23";
fn glyph(stage:&str)->&'static str{match stage{
    "reception"=>"M5 23H13L16 29H24L27 23H35V35H5ZM5 23L10 15H30L35 23M20 3V19M14 13L20 19L26 13",
    "preparation"=>"M10 6H30V36H10ZM15 3H25V10H15ZM15 17L18 20L23 14M25 18H27M15 27L18 30L23 24M25 28H27",
    "fabrication"|"milling"=>"M5 4H35V36H5ZM9 8H31V28H9ZM17 8H23V17L20 23L17 17ZM12 25H28M10 32H17M29 32H30",
    "finition"=>"M5 15Q11 9 17 14Q23 9 29 15L26 30Q17 35 8 30ZM8 30Q17 26 26 30M29 3V13M24 8H34M35 17V23M32 20H38",
    "controle"=>"M20 3L35 9V21Q35 31 20 37Q5 31 5 21V9ZM12 20L18 26L28 14",
    "prete"=>"M4 13L20 5L36 13V31L20 38L4 31ZM4 13L20 21L36 13M20 21V38M12 9L28 17M25 27L28 30L34 23",
    "livree"=>"M3 9H25V29H3ZM25 17H32L37 23V29H25ZM7 29A4 4 0 1 0 15 29M27 29A4 4 0 1 0 35 29M8 18L12 22L20 14",
    "suspendue"=>"M20 3A17 17 0 1 0 20 37A17 17 0 1 0 20 3ZM14 12H18V28H14ZM22 12H26V28H22Z",
    "annulee"=>"M20 3A17 17 0 1 0 20 37A17 17 0 1 0 20 3ZM13 13L27 27M27 13L13 27",
    "scan"=>"M4 12V5H12M28 5H36V12M4 28V35H12M28 35H36V28M5 20H35M13 15Q20 9 27 15L25 29Q20 33 15 29Z",
    "cad"=>"M4 5H36V28H4ZM20 28V35M12 35H28M12 13L20 9L28 13V22L20 26L12 22ZM12 13L20 17L28 13M20 17V26",
    "cam"=>"M4 5H36V28H4ZM20 28V35M12 35H28M10 12H30M10 17H23M10 22H18M25 19L29 23L34 16",
    "printing"=>"M5 4H35V36H5ZM10 8H30V30H10ZM16 8H24V16L20 21L16 16M12 27H28M15 24H25",
    "sintering"=>"M5 8H35V36H5ZM10 14H30V29H10ZM14 25Q9 20 14 16M20 25Q15 20 20 16M26 25Q21 20 26 16",
    "casting"=>"M7 6H24L27 18L18 23L9 18ZM27 18L33 24L30 28M6 29H34V36H6Z",
    "layering"=>"M5 26L20 18L35 26L20 34ZM5 19L20 11L35 19L20 27M5 12L20 4L35 12L20 20",
    "polymerisation"=>"M5 7H35V35H5ZM12 12H28M12 16L9 22M20 16V23M28 16L31 22M11 28H29",
    "essayage"=>"M5 14Q12 6 20 12Q28 6 35 14L31 29Q20 35 9 29ZM10 21L17 28L30 15",
    _=>GENERIC
}}
pub(crate) fn icon(stage:&str,dark:bool,active:bool,size:u16)->Element<'static,Message>{
    let path=glyph(stage);
    let color=if active{crate::ui::theme::art_color(dark)}else{if dark{"#ADB3BE"}else{"#5A636F"}.to_owned()};
    let svg=format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 40 40'><path d='{path}' fill='{color}' fill-opacity='0.07' stroke='{color}' stroke-width='1.7' stroke-linecap='round' stroke-linejoin='round'/></svg>");
    image(crate::raster_icons::handle(&svg,192,192)).width(u32::from(size)).height(u32::from(size)).into()
}
#[cfg(test)]mod tests{use super::*;#[test]fn configured_workflow_stages_have_glyphs(){for s in crate::database::OPTIONAL.iter(){assert_ne!(glyph(s.0),GENERIC);}for s in crate::database::STAGES{assert_ne!(glyph(s),GENERIC);}assert_eq!(glyph("unknown"),GENERIC);}}
