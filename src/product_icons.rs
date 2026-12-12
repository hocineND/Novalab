//! Product identity is distinct from ordinary action glyphs. Both remain workspaces.
const STOCK:&str=include_str!("../docs/brand/novastock.svg");
const DORO:&str=include_str!("../docs/brand/novadoro.svg");
pub(crate) fn svg(key:&str)->Option<&'static str> {
    match key { "novastock"=>Some(STOCK), "novadoro"=>Some(DORO), _=>None }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn product_marks_are_distinct() {
        assert_ne!(STOCK,DORO);
        for art in [STOCK,DORO] { assert!(roxmltree::Document::parse(art).is_ok()); }
        assert!(svg("stock").is_none());
    }
}
