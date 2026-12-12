//! Shared Fluent-inspired controls. Original vector symbols use the existing raster cache.
use crate::Message;
use iced::{Alignment,widget::{button,row,text,image}};
use super::theme;

/// Semantic hierarchy: a primary action advances the current task; a quiet
/// action is ancillary; destructive actions must be separately confirmed.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum ActionKind { Primary, Secondary, Quiet, Destructive }

pub(crate) fn action_kind<'a>(label:impl Into<String>,icon:&str,dark:bool,kind:ActionKind)->button::Button<'a,Message>{
    let color=if matches!(kind,ActionKind::Primary|ActionKind::Destructive){"#ffffff"}else if dark{"#e6e6e6"}else{"#323232"};
    let symbol=image(crate::nav_icons::handle(icon,color)).width(theme::ICON_SIZE).height(theme::ICON_SIZE);
    button(row![symbol,text(label.into()).size(theme::BODY)].spacing(theme::SPACE).align_y(Alignment::Center))
        .padding(theme::CONTROL_PADDING)
        .style(move|t,s|match kind{ActionKind::Primary=>theme::primary(t,s),ActionKind::Secondary=>theme::secondary(t,s),ActionKind::Quiet=>theme::quiet(t,s),ActionKind::Destructive=>theme::danger(t,s)})
}

/// Compatibility wrapper for screens awaiting task-specific redesign.
pub(crate) fn action<'a>(label:&'static str,icon:&str,dark:bool,primary:bool)->button::Button<'a,Message>{
    action_kind(label,icon,dark,if primary{ActionKind::Primary}else{ActionKind::Secondary})
}

/// Standard text input, with native editing and keyboard behavior retained.
pub(crate) fn field<'a>(placeholder:&str,value:&str)->iced::widget::TextInput<'a,Message>{
    iced::widget::text_input(placeholder,value).padding(theme::FIELD_PADDING).size(theme::BODY).style(theme::input)
}

pub(crate) fn page_header<'a>(title:&'a str,actions:impl Into<iced::Element<'a,Message>>)->iced::Element<'a,Message>{
    use iced::{Length,widget::container};
    container(row![text(title).size(theme::TITLE).width(Length::Fill),actions.into()].spacing(theme::SPACE).align_y(Alignment::Center))
        .padding([4,theme::PAGE_PADDING]).width(Length::Fill).into()
}

pub(crate) fn labelled<'a>(label:&'a str,control:impl Into<iced::Element<'a,Message>>)->iced::Element<'a,Message>{
    use iced::{Length,widget::column};
    column![text(label).size(theme::BODY),control.into()].spacing(theme::FIELD_GAP).width(Length::Fill).into()
}

pub(crate) fn empty_state<'a>(title:&'a str,description:&'a str)->iced::Element<'a,Message>{
    use iced::{Length,widget::{column,container}};
    container(column![text(title).size(theme::HEADING),text(description).size(theme::BODY).style(|t:&iced::Theme|iced::widget::text::Style{color:Some(theme::muted(t))})].spacing(theme::SPACE))
        .padding(theme::PAGE_PADDING).width(Length::Fill).style(theme::panel).into()
}

pub(crate) fn icon_action<'a>(label:&'static str,icon:&str,dark:bool,message:Option<Message>)->iced::Element<'a,Message>{
    let color=if message.is_none(){if dark{"#777777"}else{"#999999"}}else if dark{"#e6e6e6"}else{"#323232"};
    let symbol=image(crate::nav_icons::handle(icon,color)).width(theme::ICON_SIZE).height(theme::ICON_SIZE);
    let control=button(iced::widget::container(symbol).center_x(iced::Length::Fill).center_y(iced::Length::Fill))
        .width(theme::ICON_TARGET).height(theme::ICON_TARGET).padding(0).style(theme::quiet).on_press_maybe(message);
    iced::widget::tooltip(control,text(label).size(theme::CAPTION),iced::widget::tooltip::Position::Top)
        .style(theme::floating_panel).padding(6).into()
}

pub(crate) fn navigation<'a>(label:&'static str,icon:&str,dark:bool,selected:bool,compact:bool,message:Message)->iced::Element<'a,Message>{
    use iced::{Length,widget::{container,Space,tooltip}};
    let indicator=container(Space::new().height(16)).width(3).style(move |t:&iced::Theme|container::Style{
        background:if selected{Some(theme::focus_color(t).into())}else{None},
        border:iced::Border{radius:2.0.into(),..Default::default()},..Default::default()
    });
    let mut content=row![indicator,crate::nav_icons::icon(icon,dark,false)].align_y(Alignment::Center).spacing(if compact{3}else{8});
    if !compact{content=content.push(text(label).size(theme::BODY));}
    let item=button(content).padding(if compact{[7,2]}else{[7,5]}).height(theme::ICON_TARGET+4).width(Length::Fill).style(move|t,s|theme::nav_button(t,s,selected)).on_press(message);
    if compact{tooltip(item,text(label).size(theme::CAPTION),tooltip::Position::Right).padding(6).style(theme::floating_panel).into()}else{item.into()}
}

/// A single focusable disclosure control; activation changes only the menu.
pub(crate) fn navigation_group<'a>(label:&'static str,icon:&str,dark:bool,selected:bool,compact:bool,open:bool,message:Message)->iced::Element<'a,Message>{
    use iced::{Length,widget::{container,Space,tooltip}};
    if compact{return navigation(label,icon,dark,selected,true,message);}
    let indicator=container(Space::new().height(16)).width(3).style(move |t:&iced::Theme|container::Style{
        background:if selected{Some(theme::focus_color(t).into())}else{None},
        border:iced::Border{radius:2.0.into(),..Default::default()},..Default::default()
    });
    let content=row![indicator,crate::nav_icons::icon(icon,dark,false),text(label).size(theme::BODY).width(Length::Fill),crate::nav_icons::icon(if open{"chevron_down"}else{"chevron_right"},dark,false)].spacing(6).align_y(Alignment::Center);
    let item=button(content).padding([7,5]).height(theme::ICON_TARGET+4).width(Length::Fill).style(move|t,s|theme::nav_button(t,s,selected)).on_press(message);
    tooltip(item,text(if open{"Réduire la section"}else{"Développer la section"}).size(theme::CAPTION),tooltip::Position::Right).padding(6).style(theme::floating_panel).into()
}

pub(crate) fn confirmation<'a>(title:impl Into<String>,description:String,details:&'a str,dark:bool,destructive:bool,cancel:Message,confirm:Message)->iced::Element<'a,Message>{
    use iced::{Length,widget::{column,container}};
    let actions=form_actions(dark,Some(("Annuler",Some(cancel))),None,if destructive{"Confirmer la suppression"}else{"Confirmer"},if destructive{"trash"}else{"check"},if destructive{ActionKind::Destructive}else{ActionKind::Primary},Some(confirm));
    let content=column![
        text(title.into()).size(theme::TITLE),
        text(description).size(theme::BODY),
        text(details).size(theme::BODY),
        actions
    ].spacing(16);
    container(container(content).padding(theme::DIALOG_PADDING).width(Length::Fill).max_width(500).style(theme::floating_panel))
        .padding(16).center_x(Length::Fill).center_y(Length::Fill).into()
}


/// Embedded Iced 0.14 rails always exist, even without overflow. Paint only
/// the scroller: Iced draws that thumb only when content actually overflows.
fn overflow_scroll_style(theme:&iced::Theme,status:iced::widget::scrollable::Status)->iced::widget::scrollable::Style{
    let mut style=iced::widget::scrollable::default(theme,status);
    style.horizontal_rail.background=None;
    style.horizontal_rail.border=iced::Border::default();
    style.vertical_rail.background=None;
    style.vertical_rail.border=iced::Border::default();
    style.gap=None;
    style
}

/// Vertical scrolling uses the same overflow-only thumb as horizontal and
/// document scrolling. Rails are never painted, even in a short list.
pub(crate) fn vertical<'a>(content:impl Into<iced::Element<'a,Message>>)->iced::widget::Scrollable<'a,Message>{
    use iced::widget::scrollable;
    scrollable(content).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::default().width(8).scroller_width(6))).style(overflow_scroll_style)
}

/// Reserve a separate scrollbar lane instead of painting a scrollbar over
/// the controls. Iced's default scrollable overlays its rail without spacing.
pub(crate) fn horizontal<'a,M:'a>(content:impl Into<iced::Element<'a,M>>)->iced::widget::Scrollable<'a,M>{
    use iced::{Length,widget::scrollable};
    scrollable(content).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::default().width(8).scroller_width(6))).spacing(6).style(overflow_scroll_style).width(Length::Fill)
}
/// The same non-overlapping rails for zoomable document surfaces.
pub(crate) fn document_scroll<'a>(content:impl Into<iced::Element<'a,Message>>)->iced::widget::Scrollable<'a,Message>{
    use iced::{Length,widget::scrollable};
    scrollable(content).direction(scrollable::Direction::Both{
        vertical:scrollable::Scrollbar::default().width(8).scroller_width(6).spacing(6),
        horizontal:scrollable::Scrollbar::default().width(8).scroller_width(6).spacing(6)
    }).style(overflow_scroll_style).width(Length::Fill).height(Length::Fill)
}


/// Common progress semantics for transactional and persisted workflows.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum StepState{Complete,Current,Upcoming,Unknown}
pub(crate) fn step_state(index:usize,current:Option<usize>,finished:bool)->StepState{
    match current{Some(j) if index<j||(finished&&index==j)=>StepState::Complete,Some(j) if index==j=>StepState::Current,Some(_)=>StepState::Upcoming,None=>StepState::Unknown}
}
impl StepState{
    pub(crate) fn label(self)->&'static str{match self{Self::Complete=>"Terminée",Self::Current=>"En cours",Self::Upcoming=>"À venir",Self::Unknown=>"Inconnue"}}
    pub(crate) fn tone(self)->theme::Tone{match self{Self::Complete=>theme::Tone::Success,Self::Current=>theme::Tone::Warning,_=>theme::Tone::Neutral}}
    pub(crate) fn active(self)->bool{matches!(self,Self::Complete|Self::Current)}
}
pub(crate) fn task_stepper<'a>(labels:&[&'static str],current:usize,dark:bool)->iced::Element<'a,Message>{
    use iced::{Length,widget::{column,container,Space}};
    let mut line=row![].align_y(Alignment::Center).spacing(4);
    let finished=current==labels.len().saturating_sub(1);
    for (i,&label) in labels.iter().enumerate(){
        let state=step_state(i,Some(current),finished);
        if i>0{
            line=line.push(container(Space::new().height(2)).width(Length::Fill).style(move|t:&iced::Theme|container::Style{background:Some(if state.active(){theme::focus_color(t)}else{theme::muted(t)}.into()),..Default::default()}));
        }
        let marker=container(text(if state==StepState::Complete{"✓".to_owned()}else{(i+1).to_string()}).size(16)).center_x(28).center_y(28).style(move|t:&iced::Theme|{
            let p=t.extended_palette();
            let pair=if state.active(){p.primary.strong}else{p.background.weak};
            container::Style{background:Some(pair.color.into()),text_color:Some(pair.text),border:iced::Border{radius:14.0.into(),..Default::default()},..Default::default()}
        });
        let caption=if state==StepState::Current{format!("{label} · en cours")}else{label.to_owned()};
        let _=dark;
        line=line.push(column![marker,text(caption).size(theme::CAPTION)].spacing(4).align_x(Alignment::Center));
    }
    container(line).width(Length::Fill).padding([8,0]).into()
}
/// Shared form actions: cancellation, optional back/edit, then the primary action.
pub(crate) fn form_actions<'a>(dark:bool,cancel:Option<(&str,Option<Message>)>,back:Option<Message>,label:&str,icon:&str,kind:ActionKind,submit:Option<Message>)->iced::Element<'a,Message>{
    use iced::{Length,widget::container};
    let mut actions=row![].spacing(theme::SPACE).align_y(Alignment::Center);
    if let Some((label,message))=cancel{actions=actions.push(action_kind(label.to_owned(),"close",dark,ActionKind::Secondary).on_press_maybe(message));}
    if let Some(message)=back{actions=actions.push(action_kind("Modifier","back",dark,ActionKind::Secondary).on_press(message));}
    actions=actions.push(action_kind(label.to_owned(),icon,dark,kind).on_press_maybe(submit));
    // Narrow windows must not clip the final action.
    container(horizontal(actions).width(Length::Shrink)).align_x(iced::alignment::Horizontal::Right).width(Length::Fill).into()
}
pub(crate) fn save_actions<'a>(dark:bool,cancel:Option<(&str,Option<Message>)>,label:&str,save:Option<Message>)->iced::Element<'a,Message>{
    form_actions(dark,cancel,None,label,"save",ActionKind::Primary,save)
}
/// Confirmation is disabled until valid.
pub(crate) fn review_actions<'a>(dark:bool,back:Option<Message>,label:&str,confirm:Option<Message>)->iced::Element<'a,Message>{
    form_actions(dark,None,back,label,"check",ActionKind::Primary,confirm)
}
#[cfg(test)]mod workflow_semantics_tests{
    use super::*;
    #[test]fn finished_and_unknown_steps_are_not_current(){
        assert_eq!(step_state(0,Some(1),false),StepState::Complete);
        assert_eq!(step_state(1,Some(1),false),StepState::Current);
        assert_eq!(step_state(2,Some(1),false),StepState::Upcoming);
        assert_eq!(step_state(2,Some(2),true),StepState::Complete);
        assert_eq!(step_state(0,None,false),StepState::Unknown);
    }
}

pub(crate) fn notification_navigation<'a>(dark:bool,selected:bool,compact:bool,count:i64)->iced::Element<'a,Message>{
    counted_navigation("Notifications","bell",dark,selected,compact,count.max(0) as usize,format!("{count} notification(s) non lue(s)"),Message::Navigate(crate::Page::Notifications))
}
/// Shared notification treatment for attention-worthy destinations.
pub(crate) fn counted_navigation<'a>(label:&'static str,icon:&str,dark:bool,selected:bool,compact:bool,count:usize,description:String,message:Message)->iced::Element<'a,Message>{
    use iced::{Length,widget::{container,Space,tooltip,stack}};
    let bell=crate::nav_icons::icon(icon,dark,false);
    let glyph:iced::Element<'a,Message>=if count>0{
        let label=if count>99{"99+".to_owned()}else{count.to_string()};
        let badge=container(text(label).size(9)).padding([1,4]).style(|_:&iced::Theme|container::Style{
            background:Some(iced::Color::from_rgb8(185,28,28).into()),text_color:Some(iced::Color::WHITE),
            border:iced::Border{radius:20.0.into(),..Default::default()},..Default::default()
        });
        stack![container(bell).width(28).height(28).center_x(28).center_y(28),container(badge).width(32).height(28).align_x(iced::alignment::Horizontal::Right).align_y(iced::alignment::Vertical::Top)].width(32).height(28).into()
    }else{container(bell).width(32).height(28).center_x(32).center_y(28).into()};
    let indicator=container(Space::new().height(16)).width(3).style(move|t:&iced::Theme|container::Style{
        background:if selected{Some(theme::focus_color(t).into())}else{None},border:iced::Border{radius:2.0.into(),..Default::default()},..Default::default()
    });
    let mut content=row![indicator,glyph].align_y(Alignment::Center).spacing(if compact{3}else{6});
    if !compact{content=content.push(text(label).size(theme::BODY));}
    let item=button(content).padding(if compact{[7,2]}else{[7,5]}).height(theme::ICON_TARGET+4).width(Length::Fill).style(move|t,s|theme::nav_button(t,s,selected)).on_press(message);
    tooltip(item,text(if count>0{description}else{label.to_owned()}).size(theme::CAPTION),tooltip::Position::Right).padding(6).style(theme::floating_panel).into()
}

/// Limit expensive card construction, not search or filtering.
pub(crate) fn record_window<T>(items:Vec<T>,extra:usize,mut pinned:impl FnMut(&T)->bool)->(Vec<T>,usize){
    let limit=50usize.saturating_add(extra);
    let total=items.len();
    let shown=items.into_iter().enumerate().filter_map(|(i,x)|(i<limit||pinned(&x)).then_some(x)).collect();
    (shown,total)
}
pub(crate) fn more_records<'a>(shown:usize,total:usize,dark:bool)->iced::Element<'a,Message>{
    use iced::widget::column;
    let mut footer=column![text(format!("{shown} / {total} résultats affichés")).size(theme::CAPTION)].spacing(theme::SPACE);
    if shown<total{footer=footer.push(action_kind(format!("Afficher {} de plus",(total-shown).min(50)),"add",dark,ActionKind::Secondary).on_press(Message::ShowMoreRecords));}
    footer.into()
}
#[cfg(test)]mod record_window_tests{
    use super::*;
    #[test]fn keeps_pinned_record_without_duplicate_or_reordering(){
        let (shown,total)=record_window((0..500).collect::<Vec<_>>(),0,|x|*x==499);
        assert_eq!(total,500);assert_eq!(shown.len(),51);assert_eq!(shown[50],499);
        let (shown,_)=record_window((0..500).collect::<Vec<_>>(),50,|x|*x==10);
        assert_eq!(shown,(0..100).collect::<Vec<_>>());
        let (shown,_)=record_window((0..3).collect::<Vec<_>>(),usize::MAX,|_|false);
        assert_eq!(shown.len(),3);
    }
}

/// Semantic feedback for full messages, distinct from compact record status chips.
/// Legacy string-only status messages are classified conservatively; unknown
/// outcomes remain informational. Never classify a mixed outcome as success.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum FeedbackKind{Info,Success,Warning,Error}
impl FeedbackKind{
    fn tone(self)->theme::Tone{match self{Self::Info=>theme::Tone::Neutral,Self::Success=>theme::Tone::Success,Self::Warning=>theme::Tone::Warning,Self::Error=>theme::Tone::Danger}}
    fn label(self)->&'static str{match self{Self::Info=>"Information",Self::Success=>"Terminé",Self::Warning=>"Attention",Self::Error=>"Erreur"}}
    fn icon(self)->&'static str{match self{Self::Info=>"info",Self::Success=>"check",Self::Warning=>"warning",Self::Error=>"error"}}
}
pub(crate) fn legacy_feedback(message:&str)->FeedbackKind{
    let s=message.trim().to_lowercase();
    if s.contains(" | "){return FeedbackKind::Warning;}
    if ["impossible","échoué","échec","erreur","accès refusé","identifiants incorrects","mot de passe incorrect"].iter().any(|needle|s.starts_with(needle))
        ||s.split_once(" : ").is_some_and(|(prefix,_)|prefix.ends_with(" impossible")){return FeedbackKind::Error;}
    if ["vérifiez ","terminez ","enregistrez ou annulez ","fermez ","sélectionnez ","complétez ","renseignez ","saisissez "].iter().any(|needle|s.starts_with(needle)){return FeedbackKind::Warning;}
    if s.contains("en cours")||s.contains("annulé")||s.contains("annulée"){return FeedbackKind::Info;}
    if ["commande créée.","fichier associé.","classement enregistré.","photo enregistrée.","prescription enregistrée.","commande modifiée.","remise confirmée.","opération enregistrée.","identité enregistrée.","demande envoyée.","décision enregistrée.","coordonnées enregistrées.","préférence enregistrée.","organisation du laboratoire enregistrée.","identité du laboratoire enregistrée."].contains(&s.as_str()){return FeedbackKind::Success;}
    if s.starts_with("facture ")&&s.ends_with(" créée."){return FeedbackKind::Success;}
    FeedbackKind::Info
}
pub(crate) fn feedback<'a>(message:impl Into<String>,kind:FeedbackKind,dark:bool)->iced::Element<'a,Message>{
    use iced::{Length,widget::{column,container}};
    let glyph=image(crate::nav_icons::handle(kind.icon(),if dark{"#e6e6e6"}else{"#323232"})).width(theme::ICON_SIZE).height(theme::ICON_SIZE);
    container(row![glyph,column![text(kind.label()).size(theme::CAPTION),text(message.into()).size(theme::BODY)].spacing(theme::FIELD_GAP).width(Length::Fill)].spacing(theme::SPACE).align_y(Alignment::Start))
        .padding(theme::SPACE).width(Length::Fill).style(move|t|theme::status_surface(t,kind.tone())).into()
}
#[cfg(test)]mod feedback_tests{
    use super::*;
    #[test]fn conservative_legacy_outcomes(){
        assert_eq!(legacy_feedback("Prescription enregistrée."),FeedbackKind::Success);
        assert_eq!(legacy_feedback("Prescription enregistrée. | Journal : erreur"),FeedbackKind::Warning);
        assert_eq!(legacy_feedback("Enregistrement impossible : disque plein"),FeedbackKind::Error);
        assert_eq!(legacy_feedback("Sélection annulée."),FeedbackKind::Info);
        assert_eq!(legacy_feedback("Mise à jour en cours."),FeedbackKind::Info);
        assert_eq!(legacy_feedback("Vérifiez les données."),FeedbackKind::Warning);
        assert_eq!(legacy_feedback("Message non classé"),FeedbackKind::Info);
    }
}
