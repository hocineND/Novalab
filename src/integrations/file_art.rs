//! Original finite SVG file illustrations. No imported artwork or user text.
//! The application adapter supplies existing theme tokens and uses raster_icons.
use super::file_recognition::FileGlyph;

pub const GLYPHS:[FileGlyph;11]=[
    FileGlyph::Mesh,FileGlyph::Project,FileGlyph::Construction,FileGlyph::Code,
    FileGlyph::Design,FileGlyph::Document,FileGlyph::Image,FileGlyph::Archive,
    FileGlyph::Raw,FileGlyph::Generic,FileGlyph::Warning,
];
const SHEET:&str="M8 3H25L32 10V37H8ZM25 3V10H32";
pub fn detail(glyph:FileGlyph)->&'static str{
    match glyph{
        FileGlyph::Mesh=>"M12 19L20 14L28 19V28L20 33L12 28ZM12 19L20 24L28 19M20 24V33M12 28L20 14L28 28",
        FileGlyph::Project=>"M15 14H25V18H15ZM12 16H15M25 16H28V33H12V16M16 23H24M16 27H24",
        FileGlyph::Construction=>"M12 30L26 16L29 19L15 33H12ZM23 19L26 22M12 15H20M12 19H17",
        FileGlyph::Code=>"M17 20L12 25L17 30M23 20L28 25L23 30M22 17L18 33",
        FileGlyph::Design=>"M12 31V17H28M12 24Q20 11 28 24Q20 34 12 24ZM19 24H21",
        FileGlyph::Document=>"M12 17H28M12 22H28M12 27H28M12 32H22",
        FileGlyph::Image=>"M12 16H28V32H12ZM12 28L17 23L21 27L24 24L28 29M23 20A1.5 1.5 0 1 0 26 20A1.5 1.5 0 1 0 23 20",
        FileGlyph::Archive=>"M19 11V15H22V19H19V23H22V27M17 27H24V33H17Z",
        FileGlyph::Raw=>"M12 21V16H17M23 16H28V21M28 27V32H23M17 32H12V27M16 24H17M20 24H21M24 24H25",
        FileGlyph::Generic=>"M16 21Q16 17 20 17Q24 17 24 21Q24 24 20 26V28M20 32H20.1",
        FileGlyph::Warning=>"M20 15L29 32H11ZM20 21V26M20 29H20.1",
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
/// RGB is passed from trusted theme tokens. No arbitrary SVG strings or CSS
/// from file metadata enter the generated artwork. Foreground contrast and
/// selected/disabled colors remain the responsibility of the theme adapter.
pub fn svg(glyph:FileGlyph,rgb:[u8;3])->String{
    let [r,g,b]=rgb;
    let color=format!("#{r:02x}{g:02x}{b:02x}");
    format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 40 40'><path d='{SHEET}' fill='{color}' fill-opacity='0.07' stroke='{color}' stroke-width='1.7' stroke-linejoin='round'/><path d='{}' fill='none' stroke='{color}' stroke-width='1.7' stroke-linecap='round' stroke-linejoin='round'/></svg>",detail(glyph))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn distinct_art_and_theme_tokens(){
        let mut paths=std::collections::BTreeSet::new();
        for glyph in GLYPHS{
            assert!(paths.insert(detail(glyph)));
            assert!(!french_label(glyph).is_empty());
            for rgb in [[50,50,50],[230,230,230],[13,148,136]]{
                let s=svg(glyph,rgb);
                assert!(s.contains("viewBox='0 0 40 40'"));
                assert!(s.contains(&format!("#{:02x}{:02x}{:02x}",rgb[0],rgb[1],rgb[2])));
                assert!(roxmltree::Document::parse(&s).is_ok());
            }
        }
    }
}
