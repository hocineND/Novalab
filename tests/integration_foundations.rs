#![allow(dead_code, unused_imports)]
#[path = "../src/integrations/mod.rs"]
mod integrations;

/// Optional local sample; never commit proprietary catalogue files.
#[test]
#[ignore = "requires locally supplied catalogue"]
fn supplied_catalogue_acceptance(){
    use std::{fs,io::Read};
    let path=std::env::var_os("NOVALAB_CATALOGUE_FIXTURE").expect("set local fixture path");
    let file=fs::File::open(path).expect("open fixture");
    let mut bytes=Vec::new();
    file.take(8*1024*1024+1).read_to_end(&mut bytes).expect("read fixture");
    assert!(bytes.len()<=8*1024*1024,"fixture too large");
    let c=integrations::catalogue::inspect(&bytes).expect("catalogue structure");
    let r=integrations::catalogue::validation::assess(&c);
    assert_eq!(r.materials,51);
    assert_eq!(r.work_types,29);
    assert_eq!(r.material_pairs,560);
    println!("Parameter records: {}; review diagnostics: {}; omitted: {}",r.parameters,r.issues.len(),r.omitted_issues);
    // Diagnostics are evidence for manual review, not an acceptance pass.
}
