//! Shared visual tokens and semantic styles for the native application.
use iced::{Color,Theme,Border,widget::{container,button}};
pub const SPACE:u16=8;
pub const SECTION:u16=12;
pub const PAGE_PADDING:u16=16;
pub const CAPTION:u16=12;
pub const BODY:u16=14;
pub const TITLE:u16=24;
pub const CONTROL_PADDING:[u16;2]=[6,10];
pub const RADIUS:f32=6.0;
fn rgb(r:u8,g:u8,b:u8)->Color{Color::from_rgb8(r,g,b)}
fn dark(theme:&Theme)->bool{theme.palette().background.r<0.5}
fn surface(theme:&Theme)->Color{if dark(theme){rgb(34,34,37)}else{rgb(255,255,255)}}
fn outline(theme:&Theme)->Color{if dark(theme){rgb(62,62,67)}else{rgb(221,224,229)}}
pub fn palette(dark:bool,accent:&str)->Theme{
    let mut p=if dark{
        iced::theme::Palette{background:rgb(24,24,27),text:rgb(235,236,240),primary:rgb(20,120,128),success:rgb(94,198,145),danger:rgb(245,135,135)}
    }else{
        iced::theme::Palette{background:rgb(247,248,250),text:rgb(32,36,43),primary:rgb(13,117,127),success:rgb(35,126,91),danger:rgb(174,49,49)}
    };
    p.primary=match accent{"blue"=>rgb(43,99,180),"purple"=>rgb(119,76,170),"green"=>rgb(35,126,91),"slate"=>rgb(80,100,120),_=>p.primary};
    Theme::custom("Novalab".into(),p)
}
pub fn panel(theme:&Theme)->container::Style{
    container::Style{background:Some(surface(theme).into()),border:Border{color:outline(theme),width:1.0,radius:RADIUS.into()},..Default::default()}
}
pub fn sidebar(theme:&Theme)->container::Style{
    let bg=if dark(theme){rgb(29,29,32)}else{rgb(240,242,245)};
    container::Style{background:Some(bg.into()),..Default::default()}
}
pub fn chrome(theme:&Theme)->container::Style{
    container::Style{background:Some(surface(theme).into()),..Default::default()}
}
pub fn table_heading(theme:&Theme)->container::Style{
    let mut s=sidebar(theme);s.border=Border{color:outline(theme),width:1.0,radius:RADIUS.into()};s
}
pub fn muted(theme:&Theme)->Color{if dark(theme){rgb(173,179,190)}else{rgb(90,99,111)}}
pub fn nav_button(theme:&Theme,status:button::Status,selected:bool)->button::Style{
    let mut s=if selected{button::primary(theme,status)}else{button::text(theme,status)};
    s.border.radius=RADIUS.into();s
}
#[derive(Clone,Copy)]
pub enum Tone{Neutral,Success,Warning,Danger}
pub fn status_surface(theme:&Theme,tone:Tone)->container::Style{
    let (bg,fg)=match (dark(theme),tone){
        (false,Tone::Neutral)=>(rgb(233,237,242),rgb(60,73,91)),
        (false,Tone::Success)=>(rgb(226,242,233),rgb(28,108,66)),
        (false,Tone::Warning)=>(rgb(255,241,213),rgb(128,78,10)),
        (false,Tone::Danger)=>(rgb(252,231,231),rgb(158,39,39)),
        (true,Tone::Neutral)=>(rgb(48,52,61),rgb(211,219,232)),
        (true,Tone::Success)=>(rgb(30,65,48),rgb(152,226,180)),
        (true,Tone::Warning)=>(rgb(77,59,27),rgb(255,218,140)),
        (true,Tone::Danger)=>(rgb(80,40,43),rgb(255,173,173)),
    };
    container::Style{background:Some(bg.into()),text_color:Some(fg),border:Border{radius:4.0.into(),..Default::default()},..Default::default()}
}
