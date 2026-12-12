//! Shared visual tokens and semantic styles for the native application.
use iced::{Color,Theme,Border,widget::{container,button}};
pub const SPACE:f32=8.0;
pub const SECTION:f32=12.0;
pub const PAGE_PADDING:u16=16;
pub const CAPTION:u32=12;
pub const BODY:u32=14;
pub const TITLE:u32=24;
pub const HEADING:u32=18;
pub const CONTROL_PADDING:[u16;2]=[9,12];
pub const FIELD_PADDING:[u16;2]=[9,10];
pub const CONTROL_HEIGHT:u16=36;
pub const ICON_SIZE:u32=16;
pub const ICON_TARGET:u32=40;
pub const FIELD_GAP:u32=4;
pub const DIALOG_PADDING:u16=24;
pub const RADIUS:f32=8.0;
pub const CONTROL_RADIUS:f32=5.0;
fn rgb(r:u8,g:u8,b:u8)->Color{Color::from_rgb8(r,g,b)}
fn dark(theme:&Theme)->bool{theme.palette().background.r<0.5}
// Keep control fills independent of content surface roles.
fn surface(theme:&Theme)->Color{if dark(theme){rgb(43,43,43)}else{rgb(255,255,255)}}
fn content_surface(theme:&Theme)->Color{if dark(theme){rgb(43,43,43)}else{rgb(247,248,250)}}
fn card_surface(theme:&Theme)->Color{if dark(theme){rgb(53,53,53)}else{rgb(255,255,255)}}
fn elevated_surface(theme:&Theme)->Color{if dark(theme){rgb(58,58,58)}else{rgb(255,255,255)}}
fn outline(theme:&Theme)->Color{if dark(theme){rgb(63,63,63)}else{rgb(221,221,221)}}
/// Separate decorative panel borders from the visible boundaries of controls.
fn control_outline(theme:&Theme)->Color{if dark(theme){rgb(143,148,156)}else{rgb(128,134,143)}}
fn luminance(c:Color)->f32{
    fn linear(v:f32)->f32{if v<=0.04045{v/12.92}else{((v+0.055)/1.055).powf(2.4)}}
    0.2126*linear(c.r)+0.7152*linear(c.g)+0.0722*linear(c.b)
}
pub(crate) fn contrast(a:Color,b:Color)->f32{let (a,b)=(luminance(a),luminance(b));(a.max(b)+0.05)/(a.min(b)+0.05)}
fn mix(a:Color,b:Color,n:f32)->Color{Color::from_rgb(a.r+(b.r-a.r)*n,a.g+(b.g-a.g)*n,a.b+(b.b-a.b)*n)}
/// Preserve hue while ensuring the accent is visible on the current surface.
pub(crate) fn focus_color(theme:&Theme)->Color{
    let base=theme.palette().primary;
    let target=if dark(theme){Color::WHITE}else{Color::BLACK};
    for i in 0..=20{let c=mix(base,target,i as f32/20.0);if [surface(theme),content_surface(theme),card_surface(theme),elevated_surface(theme),theme.palette().background].into_iter().all(|bg|contrast(c,bg)>=3.0){return c;}}
    target
}
/// Filled controls use white glyphs and text consistently across accent modes.
fn action_fill(base:Color)->Color{
    for i in 0..=20{let c=mix(base,Color::BLACK,i as f32/20.0);if contrast(c,Color::WHITE)>=4.5{return c;}}
    Color::BLACK
}
pub fn palette(dark:bool,accent:&str)->Theme{
    let mut p=if dark{
        iced::theme::Palette{background:rgb(32,32,32),text:rgb(235,236,240),primary:rgb(20,120,128),success:rgb(94,198,145),warning:rgb(235,185,88),danger:rgb(245,135,135)}
    }else{
        iced::theme::Palette{background:rgb(240,242,245),text:rgb(32,36,43),primary:rgb(13,117,127),success:rgb(35,126,91),warning:rgb(148,95,20),danger:rgb(174,49,49)}
    };
    p.primary=match accent{"blue"=>rgb(0,95,184),"purple"=>rgb(119,76,170),"green"=>rgb(35,126,91),"slate"=>rgb(80,100,120),_=>p.primary};
    Theme::custom("Novalab",p)
}
/// Ordinary grouped content: tone and spacing, not decorative outlines.
pub fn panel(theme:&Theme)->container::Style{
    container::Style{background:Some(content_surface(theme).into()),border:Border{radius:RADIUS.into(),..Default::default()},..Default::default()}
}
/// A distinct object or summary inside a content surface.
pub fn card(theme:&Theme)->container::Style{
    container::Style{background:Some(card_surface(theme).into()),border:Border{radius:RADIUS.into(),..Default::default()},..Default::default()}
}
/// Floating content retains a visible boundary over arbitrary backgrounds.
pub fn floating_panel(theme:&Theme)->container::Style{
    container::Style{background:Some(elevated_surface(theme).into()),
        border:Border{color:outline(theme),width:1.0,radius:RADIUS.into()},
        shadow:iced::Shadow{color:Color::from_rgba(0.,0.,0.,0.17),offset:iced::Vector::new(0.,3.),blur_radius:12.},
        ..Default::default()}
}
pub fn sidebar(theme:&Theme)->container::Style{
    let bg=if dark(theme){rgb(32,32,32)}else{rgb(237,239,242)};
    container::Style{background:Some(bg.into()),..Default::default()}
}
pub fn chrome(theme:&Theme)->container::Style{
    container::Style{background:Some(surface(theme).into()),..Default::default()}
}
pub fn table_heading(theme:&Theme)->container::Style{
    card(theme)
}
pub fn muted(theme:&Theme)->Color{if dark(theme){rgb(173,179,190)}else{rgb(90,99,111)}}
pub fn nav_button(theme:&Theme,status:button::Status,selected:bool)->button::Style{
    let mut s=button::text(theme,status);
    if !matches!(status,button::Status::Disabled)&&(selected||matches!(status,button::Status::Hovered|button::Status::Pressed)){
        let base=if dark(theme){rgb(32,32,32)}else{rgb(237,239,242)};
        let accent=theme.palette().primary;
        let amount=if selected{0.16}else{0.07};
        s.background=Some(Color::from_rgb(base.r+(accent.r-base.r)*amount,base.g+(accent.g-base.g)*amount,base.b+(accent.b-base.b)*amount).into());
        s.text_color=theme.palette().text;
    }
    s.border.radius=CONTROL_RADIUS.into();s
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

pub fn primary(theme:&Theme,status:button::Status)->button::Style{
    let mut s=button::primary(theme,status);
    if !matches!(status,button::Status::Disabled){
        let base=theme.palette().primary;
        let fill=match status{button::Status::Hovered=>mix(base,Color::WHITE,0.07),button::Status::Pressed=>mix(base,Color::BLACK,0.12),_=>base};
        s.background=Some(action_fill(fill).into());s.text_color=Color::WHITE;
    }
    s.border.radius=CONTROL_RADIUS.into();s
}
pub fn secondary(theme:&Theme,status:button::Status)->button::Style{
    let mut s=button::secondary(theme,status);
    if !matches!(status,button::Status::Disabled){
        s.background=Some(match status{
            button::Status::Hovered=>if dark(theme){rgb(58,58,58)}else{rgb(249,249,249)},
            button::Status::Pressed=>if dark(theme){rgb(38,38,38)}else{rgb(240,240,240)},
            _=>surface(theme),
        }.into());
        s.text_color=theme.palette().text;
    }
    s.border=Border{color:if matches!(status,button::Status::Disabled){outline(theme)}else{control_outline(theme)},width:1.0,radius:CONTROL_RADIUS.into()};s
}
pub fn quiet(theme:&Theme,status:button::Status)->button::Style{
    let mut s=button::text(theme,status);s.border.radius=CONTROL_RADIUS.into();s
}

pub fn input(theme:&Theme,status:iced::widget::text_input::Status)->iced::widget::text_input::Style{
    use iced::widget::text_input::Status;
    let mut s=iced::widget::text_input::default(theme,status);
    s.border.radius=CONTROL_RADIUS.into();
    if !matches!(status,Status::Disabled){
        s.background=surface(theme).into();
        s.border.color=match status{
            Status::Focused{..}=>focus_color(theme),
            Status::Hovered=>muted(theme),
            _=>control_outline(theme),
        };
        s.border.width=if matches!(status,Status::Focused{..}){2.0}else{1.0};
    }
    s
}
pub fn dropdown(theme:&Theme,status:iced::widget::pick_list::Status)->iced::widget::pick_list::Style{
    use iced::widget::pick_list::Status;
    let mut s=iced::widget::pick_list::default(theme,status);
    s.background=surface(theme).into();
    s.border=Border{radius:CONTROL_RADIUS.into(),width:1.0,color:if matches!(status,Status::Active){control_outline(theme)}else{focus_color(theme)}};
    s
}

pub fn danger(theme:&Theme,status:button::Status)->button::Style{
    let mut s=button::danger(theme,status);
    if !matches!(status,button::Status::Disabled){
        let base=rgb(174,49,49);
        let fill=match status{button::Status::Hovered=>mix(base,Color::WHITE,0.07),button::Status::Pressed=>mix(base,Color::BLACK,0.12),_=>base};
        s.background=Some(action_fill(fill).into());s.text_color=Color::WHITE;
    }
    s.border.radius=CONTROL_RADIUS.into();s
}

#[cfg(test)]mod contrast_tests{
    use super::*;
    #[test]fn semantic_surfaces_are_distinct_and_readable(){
        for dark in [false,true]{
            let theme=palette(dark,"purple");
            let workspace=theme.palette().background;
            let group=content_surface(&theme);
            let object=card_surface(&theme);
            let floating=elevated_surface(&theme);
            assert_ne!(workspace,group);
            assert_ne!(group,object);
            assert_eq!(panel(&theme).border.width,0.0);
            assert_eq!(card(&theme).border.width,0.0);
            assert!(floating_panel(&theme).border.width>0.0);
            for bg in [workspace,group,object,floating]{
                assert!(contrast(theme.palette().text,bg)>=4.5);
                assert!(contrast(focus_color(&theme),bg)>=3.0);
                assert!(contrast(control_outline(&theme),bg)>=3.0);
            }
        }
    }
    #[test]fn active_controls_and_focus_have_minimum_contrast(){
        for dark in [false,true]{for accent in ["teal","blue","purple","green","slate"]{
            let theme=palette(dark,accent);
            assert!(contrast(focus_color(&theme),surface(&theme))>=3.0);
            assert!(contrast(control_outline(&theme),surface(&theme))>=3.0);
            for status in [button::Status::Active,button::Status::Hovered,button::Status::Pressed]{
                for style in [primary(&theme,status),danger(&theme,status)]{
                    match style.background{Some(iced::Background::Color(bg))=>assert!(contrast(bg,style.text_color)>=4.5),_=>panic!("expected solid action background")}
                }
            }
        }}
    }
}

pub const ACCENTS:[(&str,&str);5]=[("teal","Turquoise Novalab"),("blue","Bleu"),("purple","Violet"),("green","Vert"),("slate","Ardoise")];
thread_local!{static ART_ACCENT:std::cell::Cell<&'static str>=const{std::cell::Cell::new("teal")};}
/// Scope the accent to the synchronous view construction thread. All generated
/// SVG strings include the resolved color, so existing raster cache keys remain valid.
pub(crate) fn set_art_accent(accent:&str){ART_ACCENT.with(|a|a.set(ACCENTS.iter().find(|(key,_)|*key==accent).map(|(key,_)|*key).unwrap_or("teal")));}
pub(crate) fn art_color(dark:bool)->String{
    ART_ACCENT.with(|a|color_hex(focus_color(&palette(dark,a.get()))))
}
pub(crate) fn color_hex(c:Color)->String{format!("#{:02x}{:02x}{:02x}",(c.r*255.).round() as u8,(c.g*255.).round() as u8,(c.b*255.).round() as u8)}
pub(crate) fn swatch(theme:&Theme,status:button::Status,color:Color,selected:bool)->button::Style{
    let mut s=secondary(theme,status);
    s.border=Border{color:if selected{focus_color(theme)}else{outline(theme)},width:if selected{2.0}else{1.0},radius:22.0.into()};
    s.background=Some(surface(theme).into());
    let _=color;s
}
#[cfg(test)]mod art_tests{
    use super::*;
    #[test]fn artwork_tracks_accent_and_contrast(){
        for dark in [false,true]{
            let mut colors=std::collections::BTreeSet::new();
            for (key,_) in ACCENTS{set_art_accent(key);let c=focus_color(&palette(dark,key));assert!(contrast(c,surface(&palette(dark,key)))>=3.0);assert_eq!(art_color(dark),color_hex(c));colors.insert(art_color(dark));}
            assert_eq!(colors.len(),5);
        }
        set_art_accent("teal");
    }
}
