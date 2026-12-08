#[path="../src/brand.rs"] mod brand;
#[path="../src/icon_file.rs"] mod icon_file;
fn main(){
    let path=std::env::args_os().nth(1).expect("output icon path");
    std::fs::write(path,icon_file::ico()).expect("write icon");
}
