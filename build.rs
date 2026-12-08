#[path="src/brand.rs"] mod brand;
#[path="src/icon_file.rs"] mod icon_file;
fn main(){
    println!("cargo:rerun-if-changed=src/brand.rs");
    println!("cargo:rerun-if-changed=src/icon_file.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref()!=Ok("windows"){return;}
    let path=std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("novalab.ico");
    std::fs::write(&path,icon_file::ico()).unwrap();
    let mut res=winresource::WindowsResource::new();
    res.set_icon(path.to_str().unwrap()).set("ProductName","Novalab").set("FileDescription","Novalab - Laboratoire dentaire").set("OriginalFilename","novalab.exe").set("ProductVersion",env!("CARGO_PKG_VERSION"));
    res.compile().expect("Windows resource compilation");
}
