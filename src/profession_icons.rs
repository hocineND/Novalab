//! Professional identity pictograms; never infer permissions from an icon.
use iced::{Element,widget::image};
use crate::Message;
const GENERIC:&str="M20 4A7 7 0 1 0 20 18A7 7 0 1 0 20 4ZM5 36V30Q5 22 20 22Q35 22 35 30V36Z";
fn staff_glyph(function:&str)->&'static str{match function.trim(){
    "Prothésiste dentaire"=>"M8 9Q14 2 20 7Q26 2 32 9L29 24Q20 28 11 24ZM11 24Q20 20 29 24",
    "Céramiste"=>"M6 22Q12 16 19 21L17 32H8ZM19 21L33 5L36 8L22 25Z",
    "Technicien CFAO / CAD-CAM"=>"M4 5H36V26H4ZM20 26V33M12 33H28M12 12L20 8L28 12V20L20 24L12 20ZM12 12L20 16L28 12M20 16V24",
    "Technicien polyvalent"=>"M6 5L15 14L12 17L3 8ZM15 14L32 31L28 35L11 18M25 5L35 15L31 19L21 9ZM23 17L7 33L3 29L19 13",
    "Responsable de laboratoire"=>"M20 3L35 9V21Q35 31 20 37Q5 31 5 21V9ZM14 20L18 24L27 14",
    "Secrétaire"=>"M8 5H32V36H8ZM14 11H26M14 18H26M14 24H26M14 30H22",
    "Assistant de laboratoire"=>"M20 4A7 7 0 1 0 20 18A7 7 0 1 0 20 4ZM5 36V30Q5 22 20 22Q35 22 35 30V36M20 26V34M16 30H24",
    _=>GENERIC
}}
fn render(path:&str,view:u16,dark:bool,size:u16)->Element<'static,Message>{
    let color=crate::ui::theme::art_color(dark);
    let svg=format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {view} {view}'><path d='{path}' fill='{color}' fill-opacity='0.07' stroke='{color}' stroke-width='1.7' stroke-linecap='round' stroke-linejoin='round'/></svg>");
    image(crate::raster_icons::handle(&svg,192,192)).width(u32::from(size)).height(u32::from(size)).into()
}
pub(crate) fn staff(function:&str,dark:bool,size:u16)->Element<'static,Message>{render(staff_glyph(function),40,dark,size)}
pub(crate) fn account(function:&str,role:&str,dark:bool,size:u16)->Element<'static,Message>{
    if !function.trim().is_empty(){return staff(function,dark,size);}
    let path=match role{
        "admin"=>"M20 3L35 9V21Q35 31 20 37Q5 31 5 21V9ZM20 11L26 14V20L20 23L14 20V14ZM14 27H26M20 23V30",
        "secretary"=>staff_glyph("Secrétaire"),
        "technician"=>staff_glyph("Prothésiste dentaire"),
        _=>GENERIC,
    };
    render(path,40,dark,size)
}
pub(crate) fn dentist(dark:bool,size:u16)->Element<'static,Message>{
    render("M24 5A7 7 0 1 0 24 19A7 7 0 1 0 24 5ZM7 43V33Q7 24 18 23L24 31L30 23Q41 24 41 33V43ZM18 23L14 33L24 43L34 33L30 23M31 34Q34 31 37 34L36 39L34 37L32 39Z",48,dark,size)
}
#[cfg(test)]mod tests{use super::*;#[test]fn custom_function_is_neutral(){assert_eq!(staff_glyph(""),GENERIC);assert_eq!(staff_glyph("Autre"),GENERIC);assert_ne!(staff_glyph("Prothésiste dentaire"),GENERIC);}}
