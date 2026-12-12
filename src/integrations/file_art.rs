//! Original finite SVG file illustrations. No imported artwork or user text.
//! The application adapter supplies existing theme tokens and uses raster_icons.
use super::file_recognition::FileGlyph;

pub const GLYPHS:[FileGlyph;11]=[
    FileGlyph::Mesh,FileGlyph::Project,FileGlyph::Construction,FileGlyph::Code,
    FileGlyph::Design,FileGlyph::Document,FileGlyph::Image,FileGlyph::Archive,
    FileGlyph::Raw,FileGlyph::Generic,FileGlyph::Warning,
];
// Review 04: strong type markers, symmetric XML, connected projects, CAD profile.
const SHEET:&str=r#"<path d="M10 4H29L38 13V40Q38 44 34 44H10Q6 44 6 40V8Q6 4 10 4Z" fill="@paper" stroke="@edge" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/><path d="M29 4V13H38" fill="@fold" stroke="@edge" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>"#;
pub fn detail(glyph:FileGlyph)->&'static str {
    match glyph {
        FileGlyph::Mesh => r#"<path d="M12 19L25 13L34 23L28 36L12 32Z" fill="none" stroke="@ink" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 19L28 36M25 13L12 32M12 19L34 23M12 32L34 23" fill="none" stroke="@ink" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#,
        FileGlyph::Project => r#"<path d="M22 20V25M13 25H31M13 25V29M31 25V29" fill="none" stroke="@ink" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/><rect x="16" y="12" width="12" height="8" rx="1.5" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="8" y="29" width="10" height="8" rx="1.5" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="26" y="29" width="10" height="8" rx="1.5" fill="@ink" stroke="none" stroke-width="1.5"/>"#,
        FileGlyph::Construction => r#"<path d="M11 19H22V15H33V29H11Z" fill="@fold" stroke="@ink" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/><path d="M11 32V35M33 32V35M12 35H32M15 32L12 35L15 38M29 32L32 35L29 38" fill="none" stroke="@ink" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
        FileGlyph::Code => r#"<path d="M17 18L10 25L17 32M27 18L34 25L27 32M25 16L19 34" fill="none" stroke="@ink" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
        FileGlyph::Design => r#"<path d="M12 32C12 15 32 35 32 18" fill="none" stroke="@ink" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 32V20M32 18V30" fill="none" stroke="@ink" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/><rect x="10" y="30" width="4" height="4" rx="0.7" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="10" y="18" width="4" height="4" rx="0.7" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="30" y="16" width="4" height="4" rx="0.7" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="30" y="28" width="4" height="4" rx="0.7" fill="@ink" stroke="none" stroke-width="1.5"/>"#,
        FileGlyph::Document => r#"<rect x="12" y="18" width="19" height="2.7" rx="1.35" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="12" y="24" width="19" height="2.7" rx="1.35" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="12" y="30" width="14" height="2.7" rx="1.35" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="12" y="36" width="10" height="2.7" rx="1.35" fill="@ink" stroke="none" stroke-width="1.5"/>"#,
        FileGlyph::Image => r#"<rect x="10" y="17" width="25" height="20" rx="3" fill="@fold" stroke="@ink" stroke-width="1.8"/><circle cx="28" cy="22" r="2.8" fill="@ink" stroke="none" stroke-width="1.5"/><path d="M11 33L18 25L24 31L28 27L34 34V36H11Z" fill="@ink" stroke="none" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
        FileGlyph::Archive => r#"<rect x="6" y="7" width="36" height="35" rx="5" fill="@paper" stroke="@ink" stroke-width="1.8"/><rect x="6" y="7" width="36" height="9" rx="4" fill="@fold" stroke="@ink" stroke-width="1.8"/><path d="M24 7V26" fill="none" stroke="@ink" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/><rect x="20" y="8" width="4" height="2.5" rx="0.6" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="24" y="12" width="4" height="2.5" rx="0.6" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="20" y="16" width="4" height="2.5" rx="0.6" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="24" y="20" width="4" height="2.5" rx="0.6" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="20" y="24" width="4" height="2.5" rx="0.6" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="20" y="25" width="8" height="11" rx="2" fill="@ink" stroke="none" stroke-width="1.5"/><rect x="22.5" y="29" width="3" height="4" rx="1" fill="@paper" stroke="none" stroke-width="1.5"/>"#,
        FileGlyph::Raw => r#"<rect x="12" y="17" width="4.7" height="4.7" rx="1" fill="@fold" stroke="@ink" stroke-width="1"/><rect x="20" y="17" width="4.7" height="4.7" rx="1" fill="@ink" stroke="@ink" stroke-width="1"/><rect x="28" y="17" width="4.7" height="4.7" rx="1" fill="@ink" stroke="@ink" stroke-width="1"/><rect x="12" y="24" width="4.7" height="4.7" rx="1" fill="@ink" stroke="@ink" stroke-width="1"/><rect x="20" y="24" width="4.7" height="4.7" rx="1" fill="@ink" stroke="@ink" stroke-width="1"/><rect x="28" y="24" width="4.7" height="4.7" rx="1" fill="@fold" stroke="@ink" stroke-width="1"/><rect x="12" y="31" width="4.7" height="4.7" rx="1" fill="@ink" stroke="@ink" stroke-width="1"/><rect x="20" y="31" width="4.7" height="4.7" rx="1" fill="@ink" stroke="@ink" stroke-width="1"/><rect x="28" y="31" width="4.7" height="4.7" rx="1" fill="@ink" stroke="@ink" stroke-width="1"/>"#,
        FileGlyph::Generic => r#"<path d="M16 21C16 12 32 13 30 22C29 26 23 25 23 30" fill="none" stroke="@ink" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/><circle cx="23" cy="36" r="1.8" fill="@ink" stroke="none" stroke-width="1.5"/>"#,
        FileGlyph::Warning => r#"<path d="M23 15L36 37H10Z" fill="@warnfill" stroke="@warn" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M23 22V29" fill="none" stroke="@warn" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round"/><circle cx="23" cy="33" r="1.6" fill="@warn" stroke="none" stroke-width="1.5"/>"#,
    }
}
/// Labels are independent of shape and must accompany the illustration in UI.
pub fn french_label(glyph:FileGlyph)->&'static str{
    match glyph{
        FileGlyph::Mesh=>"Maillage 3D",FileGlyph::Project=>"Fichier de projet",
        FileGlyph::Construction=>"Fichier de conception",FileGlyph::Code=>"Fichier XML",
        FileGlyph::Design=>"Fichier de modélisation",FileGlyph::Document=>"Document",
        FileGlyph::Image=>"Image",FileGlyph::Archive=>"Archive",FileGlyph::Raw=>"Fichier brut",
        FileGlyph::Generic=>"Format inconnu",FileGlyph::Warning=>"Fichier à vérifier",
    }
}

fn hex(rgb:[u8;3])->String {
    let [r,g,b]=rgb;
    format!("#{r:02x}{g:02x}{b:02x}")
}
fn mix(a:[u8;3],b:[u8;3],p:u16)->String {
    hex(std::array::from_fn(|i|((u16::from(a[i])*(100-p)+u16::from(b[i])*p+50)/100) as u8))
}
/// Paint from the trusted theme token. Default teal retains the approved art;
/// alternate accents use the same geometry with contrast-oriented tonal mixes.
pub fn svg_for_theme(glyph:FileGlyph,rgb:[u8;3],dark:bool)->String {
    let default_teal=if dark {rgb==[67,147,153]} else {rgb==[13,117,127]};
    let (paper,fold,edge,ink)=if default_teal {
        let c=if dark {["#2e373b","#34484b","#68898c","#b5e5e4"]} else {["#f7fbfb","#e4f2f1","#91b6b8","#17656e"]};
        (c[0].to_owned(),c[1].to_owned(),c[2].to_owned(),c[3].to_owned())
    } else if dark {
        (mix([43,43,43],rgb,12),mix([43,43,43],rgb,28),mix([43,43,43],rgb,70),mix(rgb,[255,255,255],65))
    } else {
        (mix([255,255,255],rgb,4),mix([255,255,255],rgb,12),mix([255,255,255],rgb,45),mix(rgb,[0,0,0],18))
    };
    let (warnfill,warn)=if dark {("#513b22","#e7b76b")} else {("#f6e1ba","#a45e20")};
    let sheet=if glyph==FileGlyph::Archive {""} else {SHEET};
    let body=format!("{sheet}{}",detail(glyph))
        .replace("@paper",&paper).replace("@fold",&fold).replace("@edge",&edge)
        .replace("@ink",&ink).replace("@warnfill",warnfill).replace("@warn",warn);
    format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 48 48'>{body}</svg>")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn distinct_art_and_theme_tokens() {
        let mut paths=std::collections::BTreeSet::new();
        for glyph in GLYPHS {
            assert!(paths.insert(detail(glyph)));
            assert!(!french_label(glyph).is_empty());
            for dark in [false,true] {
                for rgb in [[50,50,50],[230,230,230],[13,117,127],[67,147,153],[0,95,184]] {
                    let s=svg_for_theme(glyph,rgb,dark);
                    assert!(s.contains("viewBox='0 0 48 48'"));
                    assert!(!s.contains('@'));
                    assert!(roxmltree::Document::parse(&s).is_ok());
                }
            }
            assert_ne!(svg_for_theme(glyph,[13,117,127],false),svg_for_theme(glyph,[67,147,153],true));
            assert_ne!(svg_for_theme(glyph,[13,117,127],false),svg_for_theme(glyph,[0,95,184],false));
        }
    }
}
