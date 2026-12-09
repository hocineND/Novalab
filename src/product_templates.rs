//! Manufacturer-backed product lines, not invented orderable variants.
#[derive(Debug,Clone,Copy)]
pub struct Template{pub key:&'static str,pub family:&'static str,pub name:&'static str,pub brand:&'static str,pub source:&'static str}
pub const TEMPLATES:&[Template]=&[
Template{key:"vivodent-dcl",family:"prosthetic_teeth",name:"SR Vivodent DCL",brand:"Ivoclar",source:"https://www.ivoclar.com/en_us/shop/p/teeth/srvivodentdclsetof6ad/p/564852"},
Template{key:"vitapan",family:"prosthetic_teeth",name:"VITAPAN",brand:"VITA",source:"https://www.vita-zahnfabrik.com/en/VITAPAN-Anterior-47938.html"},
Template{key:"katana-yml",family:"cad_disc",name:"KATANA Zirconia YML",brand:"Kuraray Noritake",source:"https://www.kuraraynoritake.eu/en/labside/katana-zirconia-discs/katana-zirconia-yml"},
Template{key:"emax-cad",family:"cad_block",name:"IPS e.max CAD",brand:"Ivoclar",source:"https://www.ivoclar.com/en_ca/products/digital-processes/ips-e.max-cad"},
Template{key:"emax-press",family:"press_ingot",name:"IPS e.max Press",brand:"Ivoclar",source:"https://www.ivoclar.com/en_eme/products/metal-free-ceramics/ips-e.max-press-lab"},
Template{key:"vita-vm9",family:"layering_ceramic",name:"VITA VM 9",brand:"VITA",source:"https://www.vita-zahnfabrik.com/pdb_bb1b25_en%2C27568%2C95426.html_us"},
Template{key:"palapress",family:"conventional_resin",name:"Palapress",brand:"Kulzer",source:"https://www.kulzer.com/int2/en/products/palapress.html"},
Template{key:"formlabs-denture",family:"print_resin",name:"Denture Base Resin",brand:"Formlabs",source:"https://dental.formlabs.com/products/denture-base-resin/"},
Template{key:"wiron99",family:"casting_alloy",name:"Wiron 99",brand:"BEGO",source:"https://usa.bego.com/product/wiron-99/"},
Template{key:"silky-rock",family:"gypsum",name:"Silky-Rock",brand:"Whip Mix",source:"https://whipmix.com/products/silky-rock/"},
Template{key:"elite-double32",family:"silicone",name:"Elite Double 32",brand:"Zhermack",source:"https://www.zhermack.com/en/product/elite-double-32/"},
Template{key:"elite-double8",family:"silicone",name:"Elite Double 8",brand:"Zhermack",source:"https://www.zhermack.com/en/product/elite-double-8/"},
Template{key:"geo-classic",family:"wax",name:"GEO Classic",brand:"Renfert",source:"https://www.renfert.com/en/products/materials/crown-and-bridge-waxes/geo-classic"},
Template{key:"bellavest-sh",family:"investment",name:"Bellavest SH",brand:"BEGO",source:"https://eshop.bego.com/en/products/den_70060"},
];
pub fn get(key:&str)->Option<&'static Template>{TEMPLATES.iter().find(|t|t.key==key)}
pub fn search(query:&str,family:&str)->Vec<&'static Template>{
    let query=query.to_lowercase();let terms:Vec<_>=query.split_whitespace().collect();
    TEMPLATES.iter().filter(|t|family.is_empty()||t.family==family).filter(|t|{
        let hay=format!("{} {} {}",t.name,t.brand,crate::database::family(t.family).map(|f|f.label).unwrap_or("")).to_lowercase();
        terms.iter().all(|q|hay.contains(*q))
    }).take(30).collect()
}
#[cfg(test)]mod tests{use super::*;#[test]fn registry(){let mut keys=std::collections::HashSet::new();for t in TEMPLATES{assert!(keys.insert(t.key));assert!(crate::database::family(t.family).is_some());assert!(t.source.starts_with("https://"));}assert_eq!(search("katana yml","cad_disc").len(),1);assert!(search("katana","gypsum").is_empty());}}
