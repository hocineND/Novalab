//! Professional identity pictograms; never infer permissions from an icon.
use iced::{Element,widget::image};
use crate::Message;
const GENERIC:&str=r#"<path d="M12 3a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9ZM4 21v-2a8 6 0 0 1 16 0v2Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#;
fn staff_glyph(function:&str)->&'static str{match function.trim(){
    "Prothésiste dentaire"=>r#"<path d="M4 7Q8 3 12 6Q16 3 20 7l-2 9Q12 19 6 16Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" fill-opacity="0.28"/><path d="M4 7Q8 3 12 6Q16 3 20 7l-2 9Q12 19 6 16ZM6 16q6-3 12 0" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"#,
    "Céramiste"=>r#"<path d="M5 14q4-2 6 3l-2 4H3q2-3 2-7Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" fill-opacity="0.28"/><path d="M9 14 19 3l3 3-11 11ZM5 14q4-2 6 3l-2 4H3q2-3 2-7Z" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"#,
    "Technicien CFAO / CAD-CAM"=>r#"<path d="M8 8l4-2 4 2-4 2Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" fill-opacity="0.28"/><path d="M2 3h20v14H2ZM12 17v4M7 21h10M8 8l4-2 4 2v4l-4 2-4-2ZM8 8l4 2 4-2M12 10v4" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"#,
    "Technicien polyvalent"=>r#"<path d="M15 3l6 6-2 2-6-6Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M4 3l5 5-2 2-5-5ZM9 8l12 12-2 2L7 10M15 9l-3 3M10 15l-6 6-2-2 6-6" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"#,
    "Responsable de laboratoire"=>r#"<path d="M10 3a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M4 20v-2a6 6 0 0 1 12 0v2M17 10l2 2 3-4" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"#,
    "Secrétaire"=>r#"<path d="M5 3h14v3H5Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" fill-opacity="0.28"/><path d="M5 3h14v18H5ZM8 8h8M8 12h8M8 16h5" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"#,
    "Assistant de laboratoire"=>r#"<path d="M9 3a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M3 21v-2a6 6 0 0 1 12 0v2M19 14v7M15.5 17.5h7" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"#,
    _=>GENERIC
}}
fn render(path:&str,_view:u16,dark:bool,size:u16)->Element<'static,Message>{
    let color=crate::ui::theme::art_color(dark);
    let svg=format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>{}</svg>",path.replace("currentColor",&color));
    image(crate::raster_icons::handle(&svg,192,192)).width(u32::from(size)).height(u32::from(size)).into()
}
pub(crate) fn staff(function:&str,dark:bool,size:u16)->Element<'static,Message>{render(staff_glyph(function),24,dark,size)}
pub(crate) fn account(function:&str,role:&str,dark:bool,size:u16)->Element<'static,Message>{
    if !function.trim().is_empty(){return staff(function,dark,size);}
    let path=match role{
        "admin"=>r#"<path d="M12 6.5a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 2l9 4v7c0 4-5 7-9 9-4-2-9-5-9-9V6ZM8 16v-1a4 4 0 0 1 8 0v1" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"#,
        "secretary"=>staff_glyph("Secrétaire"),
        "technician"=>staff_glyph("Prothésiste dentaire"),
        _=>GENERIC,
    };
    render(path,24,dark,size)
}
pub(crate) fn dentist(dark:bool,size:u16)->Element<'static,Message>{
    render(r#"<path d="M12 2.5a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M3 21v-4q0-5 5-5l4 4 4-4q5 0 5 5v4M8 12l-2 5 6 4 6-4-2-5M15.5 16q1-1 2.5 0 1.5-1 2.5 0l-1 3-1.5-1.5-1.5 1.5Z" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"#,24,dark,size)
}
#[cfg(test)]mod tests{use super::*;#[test]fn custom_function_is_neutral(){assert_eq!(staff_glyph(""),GENERIC);assert_eq!(staff_glyph("Autre"),GENERIC);assert_ne!(staff_glyph("Prothésiste dentaire"),GENERIC);}}
