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
Template{key:"dd-one-ml",family:"cad_disc",name:"DD cube ONE ML",brand:"Dental Direkt",source:"https://shop.dentaldirekt.de/en/products/zirconia-dd-cubeone-ml"},
Template{key:"dd-one",family:"cad_disc",name:"DD cube ONE",brand:"Dental Direkt",source:"https://shop.dentaldirekt.de/en/products/zirconia-dd-cube-one"},
Template{key:"dd-cubex-ml",family:"cad_disc",name:"DD cubeX² ML",brand:"Dental Direkt",source:"https://shop.dentaldirekt.de/en/products/zirconia-dd-cubex-ml"},
Template{key:"vita-yz-multi",family:"cad_disc",name:"VITA YZ MULTI TRANSLUCENT",brand:"VITA",source:"https://www.vita-zahnfabrik.com/pdb_CCL_en-US.html"},
Template{key:"katana-utml",family:"cad_disc",name:"KATANA Zirconia UTML",brand:"Kuraray Noritake",source:"https://www.kuraraynoritake.eu/en/labside/zirconia/katana-zirconia-utml"},
Template{key:"katana-stml",family:"cad_disc",name:"KATANA Zirconia STML",brand:"Kuraray Noritake",source:"https://www.kuraraynoritake.eu/de/labside/zirconia"},
Template{key:"katana-html-plus",family:"cad_disc",name:"KATANA Zirconia HTML PLUS",brand:"Kuraray Noritake",source:"https://www.kuraraynoritake.eu/de/labside/zirconia"},
Template{key:"katana-ht",family:"cad_disc",name:"KATANA Zirconia HT",brand:"Kuraray Noritake",source:"https://www.kuraraynoritake.eu/de/labside/zirconia"},
Template{key:"aidite-3d-pro",family:"cad_disc",name:"3D Pro Zir",brand:"Aidite",source:"https://www.aidite.com/product/detail/53/3D_Pro_Zir.html"},
Template{key:"aidite-3d-pro-max",family:"cad_disc",name:"3D Pro Zir MAX",brand:"Aidite",source:"https://www.aidite.com/product/detail/102/3D_Pro_zir_Max"},
Template{key:"upcera-st-ml",family:"cad_disc",name:"ST Multilayer",brand:"Upcera",source:"https://upcera.com/en/products/identity/23/25/st-multilayer-22"},
Template{key:"upcera-tt-ml",family:"cad_disc",name:"TT Multilayer",brand:"Upcera",source:"https://upcera.com/en/products/identity/23/27/tt-multilayer-19"},
Template{key:"upcera-tt-one",family:"cad_disc",name:"TT ONE Multilayer",brand:"Upcera",source:"https://upcera.com/en/products/identity/23/40/tt-one-multilayer-29"},
Template{key:"prettau-3",family:"cad_disc",name:"Prettau 3 Dispersive",brand:"Zirkonzahn",source:"https://zirkonzahn.com/en/prettau-zirconia/prettau-3-dispersive"},
Template{key:"phonares-ii",family:"prosthetic_teeth",name:"SR Phonares II",brand:"Ivoclar",source:"https://www.ivoclar.com/en_africa/products/removable-prosthetics/sr-phonares-ll"},
Template{key:"cerasmart-270",family:"cad_block",name:"CERASMART 270",brand:"GC",source:"https://www.gc.dental/europe/en-SA/products/cerasmart270"},
];
/// Commercial family and series are deliberately distinct from a SKU.
#[derive(Debug,Clone,Copy)]
pub struct CommercialIdentity{pub manufacturer:&'static str,pub line:&'static str,pub series:&'static str,pub material:&'static str}
impl Template{
    pub fn identity(&self)->CommercialIdentity{
        let (manufacturer,line,series,material)=match self.key{
            "katana-yml"=>("Kuraray Noritake","KATANA Zirconia","YML","Zircone"),
            "katana-utml"=>("Kuraray Noritake","KATANA Zirconia","UTML","Zircone"),
            "katana-stml"=>("Kuraray Noritake","KATANA Zirconia","STML","Zircone"),
            "katana-html-plus"=>("Kuraray Noritake","KATANA Zirconia","HTML PLUS","Zircone"),
            "katana-ht"=>("Kuraray Noritake","KATANA Zirconia","HT","Zircone"),
            "dd-one-ml"=>("Dental Direkt","DD cube ONE","ML","Zircone"),
            "dd-one"=>("Dental Direkt","DD cube ONE","","Zircone"),
            "dd-cubex-ml"=>("Dental Direkt","DD cubeX²","ML","Zircone"),
            "vita-yz-multi"=>("VITA Zahnfabrik","VITA YZ","MULTI TRANSLUCENT","Zircone"),
            "aidite-3d-pro"=>("Aidite","3D Pro Zir","","Zircone"),
            "aidite-3d-pro-max"=>("Aidite","3D Pro Zir","MAX","Zircone"),
            "upcera-st-ml"=>("Upcera","ST Multilayer","","Zircone"),
            "upcera-tt-ml"=>("Upcera","TT Multilayer","","Zircone"),
            "upcera-tt-one"=>("Upcera","TT ONE Multilayer","","Zircone"),
            "prettau-3"=>("Zirkonzahn","Prettau","3 Dispersive","Zircone"),
            "emax-cad"=>("Ivoclar","IPS e.max CAD","","Disilicate de lithium"),
            "emax-press"=>("Ivoclar","IPS e.max Press","","Disilicate de lithium"),
            "cerasmart-270"=>("GC","CERASMART","270","Composite"),
            "palapress"=>("Kulzer","Pala","Palapress","Résine acrylique"),
            "vivodent-dcl"=>("Ivoclar","SR Vivodent","DCL",""),
            "phonares-ii"=>("Ivoclar","SR Phonares II","",""),
            "vitapan"=>("VITA Zahnfabrik","VITAPAN","",""),
            _=>(self.brand,self.name,"","")
        };
        CommercialIdentity{manufacturer,line,series,material}
    }
}
/// Local exhibitor evidence supports a manufacturer suggestion, not a named
/// commercial range or an orderable reference.
pub const ALGERIAN_TEETH_MANUFACTURER:(&str,&str)=("DentArtistry","https://www.dentex.dz/fr/exhibitors/dent-artistry-247278/");
pub fn manufacturers(material:&str)->Vec<String>{
    let mut values=TEMPLATES.iter().filter(|t|!material.is_empty()&&t.identity().material==material).map(|t|t.identity().manufacturer.to_owned()).collect::<Vec<_>>();
    values.sort();values.dedup();values
}
pub fn lines(material:&str,manufacturer:&str)->Vec<String>{
    let mut values=TEMPLATES.iter().map(Template::identity).filter(|i|i.material==material&&i.manufacturer==manufacturer).map(|i|i.line.to_owned()).collect::<Vec<_>>();
    values.sort();values.dedup();values
}
pub fn series(material:&str,manufacturer:&str,line:&str)->Vec<String>{
    let mut values=TEMPLATES.iter().map(Template::identity).filter(|i|i.material==material&&i.manufacturer==manufacturer&&i.line==line&&!i.series.is_empty()).map(|i|i.series.to_owned()).collect::<Vec<_>>();
    values.sort();values.dedup();values
}
pub fn get(key:&str)->Option<&'static Template>{TEMPLATES.iter().find(|t|t.key==key)}
pub fn search(query:&str,family:&str)->Vec<&'static Template>{
    let query=query.to_lowercase();let terms:Vec<_>=query.split_whitespace().collect();
    TEMPLATES.iter().filter(|t|family.is_empty()||t.family==family).filter(|t|{
        let i=t.identity();let hay=format!("{} {} {} {} {} {} {}",t.name,t.brand,i.manufacturer,i.line,i.series,i.material,crate::database::family(t.family).map(|f|f.label).unwrap_or("")).to_lowercase();
        terms.iter().all(|q|hay.contains(*q))
    }).take(30).collect()
}
#[cfg(test)]mod tests{use super::*;#[test]fn registry(){let mut keys=std::collections::HashSet::new();for t in TEMPLATES{assert!(keys.insert(t.key));assert!(crate::database::family(t.family).is_some());assert!(t.source.starts_with("https://"));}assert_eq!(search("katana yml","cad_disc").len(),1);assert!(search("katana","gypsum").is_empty());}}

#[cfg(test)]mod commercial_tests{use super::*;#[test]fn hierarchy(){assert!(manufacturers("Zircone").contains(&"Aidite".to_owned()));assert!(lines("Zircone","Kuraray Noritake").contains(&"KATANA Zirconia".to_owned()));assert_eq!(series("Zircone","Kuraray Noritake","KATANA Zirconia").len(),5);assert!(lines("Zircone","Ivoclar").is_empty());}}
