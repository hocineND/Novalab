//! Small neutral illustrations for material families, not clinical product identification.
use iced::{Element,widget::image};
use crate::Message;
const GENERIC:&str="M4 12L20 4L36 12V30L20 38L4 30ZM4 12L20 20L36 12M20 20V38M12 8L28 16";
fn glyph(name:&str)->&'static str{
    let n=name.to_lowercase();
    if n.contains("zircon")||n.contains("pmma")||n.contains("disque"){ "M3 16C3 8 37 8 37 16V25C37 33 3 33 3 25ZM3 16C3 24 37 24 37 16M11 16C11 12 29 12 29 16C29 20 11 20 11 16Z" }
    else if n.contains("résin")||n.contains("resin")||n.contains("liquide")||n.contains("monomère"){ "M14 4H26V10H14ZM14 10V14L8 20V35H32V20L26 14V10M8 24H32M16 28H24" }
    else if n.contains("céram")||n.contains("ceram")||n.contains("plâtre")||n.contains("poudre"){ "M8 7H32L35 33Q20 38 5 33ZM8 7L12 12H28L32 7M11 24H29M15 28H25" }
    else if n.contains("métal")||n.contains("metal")||n.contains("titane")||n.contains("alliage"){ "M4 25L15 9H28L36 25L29 32H11ZM4 25H36M15 9L20 25M28 9L24 25" }
    else if n.contains("cire"){ "M6 13L20 5L34 13V28L20 36L6 28ZM6 13L20 21L34 13M20 21V36M13 9L27 17" }
    else{GENERIC}
}
pub(crate) fn icon(name:&str,dark:bool,size:u16)->Element<'static,Message>{
    let path=glyph(name);let color=crate::ui::theme::art_color(dark);
    let svg=format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 40 40'><path d='{path}' fill='{color}' fill-opacity='0.07' stroke='{color}' stroke-width='1.7' stroke-linecap='round' stroke-linejoin='round'/></svg>");
    image(crate::raster_icons::handle(&svg,192,192)).width(u32::from(size)).height(u32::from(size)).into()
}
#[cfg(test)]mod tests{use super::*;#[test]fn neutral_fallback(){assert_eq!(glyph("Autre"),GENERIC);assert_ne!(glyph("Disque zircone"),GENERIC);assert_ne!(glyph("Résine"),glyph("Disque zircone"));}}
