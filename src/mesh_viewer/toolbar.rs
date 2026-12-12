//! One compact SVG toolbar for the integrated and local viewers.
//! Uses the application's finite, lazily rasterized themed icon cache.
use iced::{Alignment,Element,Length};
use iced::widget::{button,column,container,image,pick_list,row,text,tooltip};
use super::{gpu::{self,Camera,DisplayMode,Projection},inspection,section,measurement};
use crate::ui::theme;

#[derive(Debug,Clone,Copy)]
pub(crate) enum Event{
    Fit,Zoom(i8),Orient(&'static str),Mode(DisplayMode),Projection(Projection),Integrity,
    Inspect(inspection::Event),Section(section::Event),Measure(measurement::Event),
}
#[derive(Clone,Copy)]
pub(crate) struct State{
    pub camera:Camera,pub mode:DisplayMode,pub projection:Projection,
    pub inspection:inspection::Options,pub section:section::Section,
    pub measurement:measurement::Measurement,pub can_measure:bool,pub has_colors:bool,pub has_curves:bool,pub has_texture:bool,pub integrity_open:bool,pub dark:bool,
}
pub(crate) fn icon<'a,M:Clone+'a>(key:&str,label:&'static str,dark:bool,active:bool,event:Option<M>)->Element<'a,M>{
    let color=if event.is_none(){if dark{"#777777"}else{"#999999"}}
        else if dark{"#e6e6e6"}else{"#323232"};
    let glyph=image(crate::nav_icons::handle(key,color)).width(20).height(20);
    let control=button(container(glyph).center_x(Length::Fill).center_y(Length::Fill))
        .width(36).height(36).padding(0)
        .style(move|t,s|theme::nav_button(t,s,active)).on_press_maybe(event);
    tooltip(control,text(label).size(theme::CAPTION),tooltip::Position::Top)
        .delay(std::time::Duration::from_secs(2)).style(theme::floating_panel).padding(6).into()
}
pub(crate) fn dock_items(state:State)->Vec<Element<'static,Event>>{
    let o=state.inspection;
    let wire=state.mode==DisplayMode::Wireframe;
    let colors=state.mode==DisplayMode::ScanColors;
    let d=state.dark;
    let mut tools=vec![
        icon("mesh_fit","Ajuster à la vue (F)",d,false,Some(Event::Fit)),
        icon("minus","Réduire",d,false,Some(Event::Zoom(-1))),
        icon("plus","Agrandir",d,false,Some(Event::Zoom(1))),
        icon("mesh_bounds","Boîte englobante",d,o.bounds,Some(Event::Inspect(inspection::Event::Bounds(!o.bounds)))),
        icon("mesh_axes","Axes XYZ",d,o.axes,Some(Event::Inspect(inspection::Event::Axes(!o.axes)))),
        icon("mesh_backfaces","Afficher les faces arrière",d,o.backfaces&&!wire,(!wire).then_some(Event::Inspect(inspection::Event::Backfaces(!o.backfaces)))),
        icon("mesh_wire","Mode filaire",d,wire,Some(Event::Mode(if wire{DisplayMode::Solid}else{DisplayMode::Wireframe}))),
        icon("mesh_colors","Couleurs du scan",d,colors,state.has_colors.then_some(Event::Mode(if colors{DisplayMode::Solid}else{DisplayMode::ScanColors}))),
        icon("mesh_integrity","Contrôler le maillage",d,state.integrity_open,Some(Event::Integrity)),
        icon("mesh_section","Coupe 3D",d,state.section.active(),Some(Event::Section(state.section.toggle_event()))),
        icon("mesh_measure","Mesurer (modèle unique et opaque)",d,state.measurement.enabled,state.can_measure.then_some(Event::Measure(measurement::Event::Toggle)))
    ];
    if state.has_curves{
        tools.push(icon("mesh_curves","Afficher les courbes et polylignes",d,o.curves,Some(Event::Inspect(inspection::Event::Curves(!o.curves)))));
    }
    if state.has_texture{
        tools.push(icon("mesh_texture","Texture intégrée",d,o.textures&&!wire,(!wire).then_some(Event::Inspect(inspection::Event::Textures(!o.textures)))));
    }
    tools.push(icon("mesh_cube","Afficher / masquer le cube d’orientation",d,o.cube,Some(Event::Inspect(inspection::Event::Cube(!o.cube)))));
    tools
}
pub(crate) fn dock(state:State)->Element<'static,Event>{
    crate::ui::horizontal(row(dock_items(state)).spacing(2).align_y(Alignment::Center)).into()
}
pub(crate) fn setting<'a,M:Clone+'a>(key:&str,label:&'static str,value:&str,dark:bool,active:bool,show_text:bool,event:M)->Element<'a,M>{
    if !show_text{return icon(key,label,dark,active,Some(event));}
    let glyph=image(crate::nav_icons::handle(key,if dark{"#e6e6e6"}else{"#323232"})).width(18).height(18);
    tooltip(button(row![glyph,text(value.to_owned()).size(12)].spacing(4).align_y(Alignment::Center)).height(36).padding([4,6]).style(move|t,s|theme::nav_button(t,s,active)).on_press(event),text(label).size(theme::CAPTION),tooltip::Position::Top).delay(std::time::Duration::from_secs(2)).style(theme::floating_panel).padding(6).into()
}
pub(crate) fn options(state:State)->Element<'static,Event>{
    let o=state.inspection;
    let current=gpu::current_orientation(state.camera.yaw,state.camera.pitch);
    let views=pick_list(gpu::VIEWS.to_vec(),(current!="Libre").then_some(current),Event::Orient).placeholder("Vue libre");
    let projection=pick_list(vec![Projection::Orthographic,Projection::Perspective],Some(state.projection),Event::Projection);
    let rotation=pick_list(inspection::Rotation::ALL.to_vec(),Some(o.rotation),|v|Event::Inspect(inspection::Event::Rotation(v)));
    column![crate::ui::horizontal(row![views,projection,rotation].spacing(6).align_y(Alignment::Center)),context(state)].spacing(4).into()
}
pub(crate) fn context(state:State)->Element<'static,Event>{
    let o=state.inspection;
    let mut panel=column![].spacing(4);
    if o.axes{panel=panel.push(text("X rouge · Y vert · Z bleu · centre de la boîte").size(12));}
    if state.section.active(){panel=panel.push(section::controls(state.section,state.dark).map(Event::Section));}
    if state.can_measure&&state.measurement.enabled{panel=panel.push(measurement::controls(state.measurement,true,state.dark).map(Event::Measure));}
    panel.into()
}
pub(crate) fn controls(state:State)->Element<'static,Event>{column![dock(state),options(state)].spacing(4).into()}
/// Extents are from raw f64 bounds, not normalized GPU coordinates.
pub(crate) fn dimensions(mesh:&super::Mesh,m:measurement::Measurement)->Element<'static,Event>{
    let bounds=mesh.bounds();
    let [x,y,z]:[f64;3]=std::array::from_fn(|i|bounds.max[i]-bounds.min[i]);
    let single=mesh.members.is_empty();
    let mm=single&&m.confirmed_mm();
    let unit=if mm{"mm (confirmés)"}else{"unités du fichier"};
    let mut panel=column![text(format!("{} : X {x:.2} · Y {y:.2} · Z {z:.2} · {unit}",if single{"Dimensions"}else{"Dimensions globales"})).size(13)].spacing(3);
    if single&&!m.enabled{
        panel=panel.push(iced::widget::checkbox(m.confirmed_mm()).label("Le fichier est en mm (confirmé)").on_toggle(|v|Event::Measure(measurement::Event::Millimetres(v))));
    }
    if !single{panel=panel.push(text("Échelle et repère communs non vérifiés.").size(12));}
    panel.into()
}
pub(crate) fn viewport<'a,M:Clone+'a>(surface:Element<'a,M>,cube:Option<Element<'a,M>>,height:Length,dark:bool)->Element<'a,M>{
    use iced::alignment::{Horizontal,Vertical};
    let base=container(surface).width(Length::Fill).height(height).style(move|_:&iced::Theme|container::Style{
        background:Some(if dark{iced::Color::from_rgb8(26,34,45)}else{iced::Color::from_rgb8(230,233,238)}.into()),..Default::default()
    });
    let mut stack=iced::widget::Stack::new().push(base).width(Length::Fill).height(height);
    if let Some(cube)=cube{stack=stack.push(container(cube).width(Length::Fill).height(Length::Fill).align_x(Horizontal::Right).align_y(Vertical::Top).padding(5));}
    stack.into()
}
pub(crate) fn cube(camera:Camera)->Element<'static,Event>{
    let widget:Element<'static,&'static str>=super::orientation_cube::Cube::new(camera.yaw,camera.pitch).into();
    widget.map(Event::Orient)
}
#[cfg(test)]
mod tests{
    #[test]fn section_button_toggles_a_real_plane(){
        let mut section=super::section::Section::default();
        assert!(!section.active());section.update(section.toggle_event());assert!(section.active());
        section.update(section.toggle_event());assert!(!section.active());
    }
}
