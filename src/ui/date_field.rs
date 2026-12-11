use crate::{App,Message,calendar::{Target,MONTHS,weekday,days}};
use iced::{Element,Length,widget::{button,column,row,text,container,Space}};
pub(crate) fn field(a:&App,target:Target)->Element<'_,Message>{
    let (value,change,label)=match target{Target::Reception=>(&a.rx.received,Message::Received as fn(String)->Message,"Date de réception"),Target::Order=>(&a.rx.due,Message::Due as fn(String)->Message,"Date de livraison"),Target::Revision=>(&a.production.revised_due,Message::RevisedDue as fn(String)->Message,"Échéance"),Target::Agenda=>(&a.agenda_date,Message::AgendaDate as fn(String)->Message,"Date de l’événement")};
    let mut body=column![crate::ui::controls::labelled(label,row![crate::ui::controls::field(if target==Target::Agenda{"Aujourd’hui (ou JJ/MM/AAAA)"}else{"JJ/MM/AAAA"},value).on_input(change),crate::ui::controls::action("Calendrier","calendar",a.dark,false).on_press(Message::ToggleCalendar(target))].spacing(6))].spacing(6);
    if let Some(c)=a.calendar.filter(|c|c.target==target){
        let mut grid=column![row![crate::ui::controls::icon_action("Mois précédent","back",a.dark,Some(Message::ShiftCalendar(-1))),container(text(format!("{} {}",MONTHS[(c.month-1) as usize],c.year))).center_x(Length::Fill),crate::ui::controls::icon_action("Mois suivant","forward",a.dark,Some(Message::ShiftCalendar(1)))].spacing(4).align_y(iced::Alignment::Center)].spacing(5);
        let mut header=row![].spacing(3);
        for d in ["Lu","Ma","Me","Je","Ve","Sa","Di"]{header=header.push(container(text(d).size(12)).center_x(Length::Fill));}
        grid=grid.push(header);
        let offset=weekday(c.year,c.month) as i32;
        let weeks=(offset+days(c.year,c.month) as i32+6)/7;
        for week in 0..weeks{let mut line=row![].spacing(3);for col in 0..7{let d=week*7+col-offset+1;if d<1||d>days(c.year,c.month) as i32{line=line.push(Space::new().width(Length::Fill).height(32));}else{let selected=c.date(d as u32).as_deref()==Some(value.as_str());line=line.push(button(container(text(d.to_string()).size(13)).center_x(Length::Fill).center_y(Length::Fill)).style(if selected{crate::ui::theme::primary}else{crate::ui::theme::quiet}).width(Length::Fill).height(32).padding(0).on_press(Message::CalendarDay(d as u32)));}}grid=grid.push(line);}
        grid=grid.push(row![crate::ui::controls::action("Aujourd’hui","calendar",a.dark,false).on_press(Message::CalendarToday),crate::ui::controls::icon_action("Fermer le calendrier","close",a.dark,Some(Message::ToggleCalendar(target)))].spacing(6));
        body=body.push(container(grid).style(super::theme::panel).padding(10).width(Length::Fill));
    }
    body.into()
}
