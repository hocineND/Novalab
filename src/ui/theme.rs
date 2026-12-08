use iced::{Color,Theme,Border,widget::container};
fn rgb(r:u8,g:u8,b:u8)->Color{Color::from_rgb8(r,g,b)}
pub fn palette(dark:bool,accent:&str)->Theme{
    let mut p=if dark{
        iced::theme::Palette{background:rgb(24,30,34),text:rgb(229,236,239),primary:rgb(20,120,128),success:rgb(57,163,120),danger:rgb(225,91,91)}
    }else{
        iced::theme::Palette{background:rgb(242,246,247),text:rgb(31,47,55),primary:rgb(13,117,127),success:rgb(35,126,91),danger:rgb(190,55,55)}
    };
    p.primary=match accent{"blue"=>rgb(43,99,180),"purple"=>rgb(119,76,170),"green"=>rgb(35,126,91),"slate"=>rgb(80,100,120),_=>p.primary};
    Theme::custom("Novalab".into(),p)
}
pub fn panel(theme:&Theme)->container::Style{
    let dark=theme.palette().background.r<0.5;
    let bg=if dark{rgb(34,43,48)}else{rgb(255,255,255)};
    container::Style{background:Some(bg.into()),border:Border{color:if dark{rgb(52,65,72)}else{rgb(216,225,229)},width:1.0,radius:8.0.into()},..Default::default()}
}
pub fn sidebar(theme:&Theme)->container::Style{
    let dark=theme.palette().background.r<0.5;
    let bg=if dark{rgb(29,38,43)}else{rgb(231,239,241)};
    container::Style{background:Some(bg.into()),..Default::default()}
}
