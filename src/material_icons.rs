//! Small neutral illustrations for material families, not clinical product identification.
use iced::{Element,widget::image};
use crate::Message;
const GENERIC:&str=r#"<path d="M4 3h16v5H4Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" fill-opacity="0.28"/><path d="M4 3h16v18H4ZM4 8h16M8 12h8M8 16h5" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"#;
fn glyph(name:&str)->&'static str{
    let n=name.to_lowercase();
    if n.contains("zircon")||n.contains("pmma")||n.contains("disque"){ r#"<path d="M2.5 9c0 6 19 6 19 0v6c0 6-19 6-19 0Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" fill-opacity="0.28"/><path d="M2.5 9c0-6 19-6 19 0s-19 6-19 0v6c0 6 19 6 19 0V9M7 9c0-2 10-2 10 0s-10 2-10 0Z" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"# }
    else if n.contains("résin")||n.contains("resin")||n.contains("liquide")||n.contains("monomère"){ r#"<path d="M6 14h12v7H6Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" fill-opacity="0.28"/><path d="M9 3h6v4H9ZM9 7v3l-3 3v8h12v-8l-3-3V7M6 14h12" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"# }
    else if n.contains("céram")||n.contains("ceram")||n.contains("plâtre")||n.contains("poudre"){ r#"<path d="M6 3h12l3 18H3Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" fill-opacity="0.28"/><path d="M6 3h12l3 18H3ZM6 3l2 4h8l2-4M7 15h10M9 18h6" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"# }
    else if n.contains("métal")||n.contains("metal")||n.contains("titane")||n.contains("alliage"){ r#"<path d="M7 7h10l4 9H3Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" fill-opacity="0.28"/><path d="M3 16 7 7h10l4 9-3 4H6ZM3 16h18M7 7l3 9M17 7l-3 9" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"# }
    else if n.contains("cire"){ r#"<path d="M3 7 12 3 21 7l-9 4Z" fill="currentColor" fill-rule="evenodd" stroke="none" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" fill-opacity="0.28"/><path d="M3 7 12 3 21 7v10l-9 4-9-4ZM3 7l9 4 9-4M12 11v10" fill="none" fill-rule="evenodd" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"# }
    else{GENERIC}
}
pub(crate) fn icon(name:&str,dark:bool,size:u16)->Element<'static,Message>{
    let path=glyph(name);let color=crate::ui::theme::art_color(dark);
    let svg=format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>{}</svg>",path.replace("currentColor",&color));
    image(crate::raster_icons::handle(&svg,192,192)).width(u32::from(size)).height(u32::from(size)).into()
}
#[cfg(test)]mod tests{use super::*;#[test]fn neutral_fallback(){assert_eq!(glyph("Autre"),GENERIC);assert_ne!(glyph("Disque zircone"),GENERIC);assert_ne!(glyph("Résine"),glyph("Disque zircone"));}}
