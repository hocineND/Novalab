use crate::{App,Message,Page};
use iced::{Element,Length};
use iced::widget::{button,column,container,row,text};
use super::{pages,theme,controls};

/// Shared native mesh viewport for the dossier and inbox.
pub(crate) fn mesh_controls(a:&App)->Element<'_,Message>{
    use crate::mesh_viewer::{gpu::{Camera,ModelView,DisplayMode,ViewerEvent},toolbar};
    let Some((owner,id,p))=&a.digital_preview else{return text("Aucun modèle sélectionné.").into();};
    let Some(mesh)=&p.mesh else{return text("Aperçu 3D indisponible.").into();};
    let camera=Camera{yaw:p.yaw,pitch:p.pitch,zoom:p.zoom,pan:p.pan};
    let surface:Element<'_,ViewerEvent>=iced::widget::shader(ModelView{mesh:mesh.clone(),camera,owner:*owner,asset:*id,expanded:a.mesh_expanded,mode:a.mesh_mode,styles:a.mesh_scene_styles.clone(),projection:a.mesh_projection,section:a.mesh_section,measurement:a.mesh_measurement,inspection:a.mesh_inspection,texture:if a.mesh_inspection.textures{mesh.embedded_texture()}else{None}})
        .width(Length::Fill).height(if a.mesh_expanded{Length::Fill}else{Length::Fixed(400.0)}).into();
    let surface=surface.map(|event|match event{
        ViewerEvent::Drag(owner,asset,dx,dy,pan)=>Message::MeshDrag(owner,asset,dx,dy,pan),
        ViewerEvent::Gesture(owner,asset,dx,dy,ratio,pan)=>Message::MeshGesture(owner,asset,dx,dy,ratio,pan),
        ViewerEvent::Wheel(owner,asset,steps)=>Message::MeshWheel(owner,asset,steps),
        ViewerEvent::Pick(owner,asset,hit)=>Message::MeshPick(owner,asset,hit),
        ViewerEvent::ToggleExpanded=>Message::MeshExpand,
        ViewerEvent::Reset=>Message::ResetMesh,
    });
    fn tool(event:toolbar::Event)->Message{
        match event{
            toolbar::Event::Fit=>Message::ResetMesh,
            toolbar::Event::Integrity=>Message::MeshIntegrity,
            toolbar::Event::Zoom(v)=>Message::ZoomMesh(v),
            toolbar::Event::Orient(v)=>Message::OrientMesh(v),
            toolbar::Event::Mode(v)=>Message::MeshMode(v),
            toolbar::Event::Projection(v)=>Message::MeshProjection(v),
            toolbar::Event::Inspect(v)=>Message::MeshInspect(v),
            toolbar::Event::Section(v)=>Message::MeshSection(v),
            toolbar::Event::Measure(v)=>Message::MeshMeasure(v),
        }
    }
    let tools=toolbar::controls(toolbar::State{
        camera,mode:a.mesh_mode,projection:a.mesh_projection,inspection:a.mesh_inspection,
        section:a.mesh_section,measurement:a.mesh_measurement,has_colors:mesh.colors().is_some(),has_curves:!mesh.curves().is_empty(),has_texture:mesh.embedded_texture().is_some(),integrity_open:a.mesh_integrity.open,
        can_measure:mesh.members.is_empty()&&a.mesh_mode!=DisplayMode::Wireframe,dark:a.dark,
    }).map(tool);
    let header=row![
        text("Visionneuse 3D").size(theme::HEADING).width(Length::Fill),
        toolbar::icon("expand",if a.mesh_expanded{"Réduire la visionneuse"}else{"Agrandir la visionneuse"},a.dark,a.mesh_expanded,Some(Message::MeshExpand)),
        toolbar::icon("close","Fermer l’aperçu",a.dark,false,Some(Message::CloseDigitalPreview))
    ].spacing(4).align_y(iced::Alignment::Center);
    let cube=toolbar::cube(camera).map(tool);
    let viewport=toolbar::viewport(surface,a.mesh_inspection.cube.then_some(cube),if a.mesh_expanded{Length::Fill}else{Length::Fixed(400.0)},a.dark);
    let mut panel=column![header,tools].spacing(6).width(Length::Fill).height(if a.mesh_expanded{Length::Fill}else{Length::Shrink});
    if a.mesh_integrity.open{panel=panel.push(crate::mesh_viewer::integrity::panel(&a.mesh_integrity));}
    if mesh.control_polygon{panel=panel.push(text("DCM : points de contrôle reliés, courbe exacte non garantie.").size(theme::CAPTION));}
    if mesh.texture_warning{panel=panel.push(text("Certaines textures DCM ne sont pas affichées (format ou scène multiple).").size(theme::CAPTION));}
    if mesh.curve_warning{panel=panel.push(text("Certaines courbes ou surfaces libres ne sont pas prises en charge.").size(theme::CAPTION));}
    if a.mesh_inspection.bounds{panel=panel.push(toolbar::dimensions(mesh,a.mesh_measurement).map(tool));}
    panel=panel.push(viewport);
    if a.mesh_section.contour_active(){
        panel=panel.push(crate::mesh_viewer::contour::view(mesh.clone(),a.mesh_section,&a.mesh_scene_styles).map(Message::MeshSection));
    }
    panel=panel.push(text("Clic droit : rotation · Clic gauche ou milieu : déplacement · Molette : zoom").size(theme::CAPTION))
        .push(text("Tactile : 1 doigt pour tourner · 2 doigts pour déplacer et zoomer").size(theme::CAPTION))
        .push(text("Axes du fichier · visualisation non métrologique").size(theme::CAPTION));
    if !a.mesh_scene_ids.is_empty(){
        use crate::mesh_viewer::scene::Tint;
        let mut models=column![row![text("Modèles").size(theme::HEADING).width(Length::Fill),
            controls::action_kind("Tout afficher","eye",a.dark,controls::ActionKind::Secondary).on_press(Message::MeshShowAll(true))].align_y(iced::Alignment::Center)].spacing(4);
        for (i,id) in a.mesh_scene_ids.iter().copied().enumerate(){
            let Some(file)=a.digital_linked.iter().find(|f|f.id==id)else{continue;};
            let style=a.mesh_scene_styles.get(i).copied().unwrap_or_default();
            let visible=iced::widget::checkbox(style.visible).label(file.name.clone()).on_toggle(move|v|Message::MeshVisible(id,v)).width(Length::Fill);
            let tint=iced::widget::pick_list(Tint::ALL.to_vec(),Some(style.tint),move|v|Message::MeshTint(id,v));
            let opacity=iced::widget::slider(0..=100,style.opacity,move|v|Message::MeshOpacity(id,v)).step(5u8).width(Length::Fill);
            let isolate=controls::icon_action("Isoler ce modèle","expand",a.dark,Some(Message::MeshIsolate(id)));
            models=models.push(row![visible,isolate].align_y(iced::Alignment::Center))
                .push(row![tint,opacity,text(format!("{} %",style.opacity)).size(theme::CAPTION)].spacing(6).align_y(iced::Alignment::Center));
        }
        panel=panel.push(models).push(text("Coordonnées communes supposées · alignement non vérifié · transparence indicative").size(theme::CAPTION));
    }
    panel.into()
}

pub(crate) fn view(a: &App) -> Element<'_,Message> {
    theme::set_art_accent(&a.accent);
    if a.digital_job.is_some(){
        return container(container(column![text("Opération numérique en cours…").size(theme::TITLE),text("Examen, copie ou vérification des fichiers. Les originaux sont conservés.")].spacing(theme::SPACE).padding(theme::PAGE_PADDING)).max_width(440).style(theme::panel)).center_x(Length::Fill).center_y(Length::Fill).into();
    }
    if a.backup_job.is_some(){
        return container(container(column![text("Sauvegarde en cours…").size(theme::TITLE),text("Copie et vérification des données. Les autres opérations reprendront après la sauvegarde.").size(theme::BODY)].spacing(theme::SPACE).padding(theme::PAGE_PADDING)).max_width(440).style(theme::panel)).center_x(Length::Fill).center_y(Length::Fill).into();
    }
    let Some(user)=&a.account else{
        return login_view(a);
    };
    if !a.digital_drop.is_empty(){
        let mut files=column![].spacing(theme::SPACE);
        for (i,entry) in a.digital_drop.iter().enumerate(){
            let name=entry.path.file_name().unwrap_or(entry.path.as_os_str()).to_string_lossy().into_owned();
            let mut choices=if entry.path.is_dir(){vec![crate::database::AssetCategory::Cad,crate::database::AssetCategory::Scan,crate::database::AssetCategory::Cam,crate::database::AssetCategory::Unclassified,crate::database::AssetCategory::Other]}else{crate::database::AssetCategory::ALL.into_iter().filter(|c|crate::integrations::import_policy::compatible(&name,*c)).collect::<Vec<_>>()};
            if let Some(review)=&entry.review{if !choices.contains(&review.category){choices.push(review.category);}}
            let mut item=column![row![file_icon(name_glyph(&name),a.dark),text(name).width(Length::Fill),controls::icon_action("Retirer","close",a.dark,Some(Message::RemoveDigitalDrop(i)))].align_y(iced::Alignment::Center),
                iced::widget::pick_list(choices.clone(),Some(entry.category),move|category|Message::DigitalCategory(i,category)).width(Length::Fill)].spacing(theme::SPACE);
            if let Some(review)=&entry.review{item=item.push(text(format!("{} · {}",review.format,review.confidence)).size(theme::CAPTION)).push(text(&review.detail).size(theme::CAPTION));}
            if choices.is_empty(){item=item.push(text("Type de fichier interdit. Retirez cet élément.").size(theme::CAPTION));}
            if entry.duplicate_detected{item=item.push(text("Contenu identique détecté.").size(theme::CAPTION)).push(iced::widget::checkbox(entry.allow_duplicate).label("Importer une copie distincte").on_toggle(move|allow|Message::DigitalAllowDuplicate(i,allow)));}
            files=files.push(item);
        }
        let all_reviewed=a.digital_drop.iter().all(|entry|entry.review.is_some());
        let import_allowed=all_reviewed&&a.digital_drop.iter().all(|entry|entry.review.as_ref().is_some_and(|review|review.can_import));
        let destination=if a.digital_drop_inbox{"Destination : À classer".to_owned()}else if let Some(target)=&a.digital_target{format!("Destination choisie : {}",target.label)}else{"Choisissez la commande ou À classer".into()};
        let selector=column![digital_target_selector(a),row![button(text("À classer")).width(Length::Shrink).style(if a.digital_drop_inbox{theme::primary}else{theme::secondary}).on_press(Message::DigitalDropInbox),text(destination).width(Length::Fill)].spacing(theme::SPACE).align_y(iced::Alignment::Center)].spacing(theme::SPACE);
        let mut panel=column![text("Importer des fichiers et dossiers").size(theme::TITLE),text(format!("{} élément(s) en attente. Aucun fichier copié.",a.digital_drop.len())),selector,crate::ui::controls::vertical(files).height(Length::Fill),text("Examen limité aux fichiers sélectionnés. Les propositions reposent sur le format, jamais sur une identité ou une fonction clinique. Vérifiez le classement et la destination avant de continuer.").size(theme::CAPTION)].spacing(theme::SECTION).padding(theme::PAGE_PADDING);
        if !a.digital_error.is_empty(){panel=panel.push(crate::ui::controls::vertical(text(&a.digital_error).size(theme::CAPTION)).height(100));}
        let primary=if all_reviewed{"Importer"}else{"Examiner les fichiers"};
        let destination_confirmed=a.digital_drop_inbox||a.digital_target.is_some();
        let panel=panel.push(row![controls::action_kind("Annuler","close",a.dark,controls::ActionKind::Secondary).on_press(Message::CancelDigitalDrop),controls::action_kind(primary,"upload",a.dark,controls::ActionKind::Primary).on_press_maybe((!all_reviewed||(import_allowed&&destination_confirmed)).then_some(Message::ConfirmDigitalImport))].spacing(theme::SPACE));
        return container(container(panel).max_width(600).height(Length::Fill).style(theme::panel)).padding(theme::PAGE_PADDING).center_x(Length::Fill).center_y(Length::Fill).into();
    }
    if let Some((order,_,format))=a.documents.print_choice{
        let reference=a.orders.iter().find(|o|o.id==order).map(|o|o.reference.as_str()).unwrap_or("Commande");
        let mut formats=column![].spacing(theme::SPACE);
        for choice in crate::pdf_viewer::PrintFormat::ALL{
            formats=formats.push(iced::widget::radio(choice.label(),choice,Some(format),Message::ChoosePrintFormat));
        }
        let panel=column![text("Impression").size(theme::TITLE),text(reference).size(theme::HEADING),formats,text("L’aperçu permet de vérifier le format avant l’impression Windows.").size(theme::CAPTION),row![controls::action_kind("Annuler","close",a.dark,controls::ActionKind::Secondary).on_press(Message::ClosePrintChooser),controls::action_kind("Aperçu","eye",a.dark,controls::ActionKind::Primary).on_press(Message::PreviewPrintChoice)].spacing(theme::SPACE)].spacing(theme::SECTION).padding(theme::PAGE_PADDING);
        return container(container(panel).max_width(480).style(theme::panel)).center_x(Length::Fill).center_y(Length::Fill).into();
    }
    if a.page==Page::Payments&&a.billing.receipt_discard{
        return super::controls::confirmation("Abandonner le règlement ?","Le versement en cours n’a pas été enregistré.".into(),"Le montant saisi et la répartition seront effacés. Les factures et les règlements déjà enregistrés restent inchangés.",a.dark,false,Message::PaymentKeep,Message::PaymentDiscard);
    }
    if let Some(action)=a.record_action{
        let description=match action{
            crate::database::RecordAction::DeleteDentist(id)|crate::database::RecordAction::ArchiveDentist(id)|crate::database::RecordAction::RestoreDentist(id)=>a.dentists.iter().find(|d|d.id==id).map(|d|d.name.clone()).unwrap_or_default(),
            crate::database::RecordAction::CancelOrder(id)|crate::database::RecordAction::RecoverOrder(id)=>a.orders.iter().find(|o|o.id==id).map(|o|o.reference.clone()).unwrap_or_default(),
            crate::database::RecordAction::DeleteAgenda(id)=>a.agenda.iter().find(|d|d.id==id).map(|d|d.title.clone()).unwrap_or_default(),
            crate::database::RecordAction::DeletePrescription(id)=>a.production.prostheses.iter().find(|d|d.id==id).map(|d|format!("{} · {} · {}",d.kind,d.material,crate::dental_catalogue::format_fdi(&d.teeth))).unwrap_or_default()
        };
        let details=if action.deletes(){"Suppression définitive. Les dossiers liés ou déjà utilisés sont protégés. Aucun fichier numérique ne sera supprimé."}else{"L’historique, les commandes et les factures sont conservés."};
        return super::controls::confirmation(action.label(),description,details,a.dark,action.deletes(),Message::CancelRecordAction,Message::ConfirmRecordAction);
    }
    let nav_width=if a.compact_nav{64}else{208};
    let mut header=row![crate::ui::controls::icon_action("Afficher ou réduire la navigation","menu",a.dark,Some(Message::ToggleNavigation))].spacing(8).align_y(iced::Alignment::Center);
    if !a.compact_nav{header=header.push(text("Novalab").size(19));}
    let mut nav=column![].spacing(4).padding(8).width(Length::Fill);
    for group in super::shell::TOP{
        if group.label=="Dossiers"{
            let dossiers=crate::app::permissions::page_allowed(user.role,Page::Dossiers);
            let shelf=super::shell::shelf_visible(user.role,a.shelf_pending);
            if dossiers{
                nav=nav.push(controls::navigation("Dossiers","folder",a.dark,a.page==Page::Dossiers,a.compact_nav,Message::Navigate(Page::Dossiers)));
            }
            if shelf{
                let item=controls::counted_navigation("À classer","inbox",a.dark,a.page==Page::DigitalInbox,a.compact_nav,a.shelf_pending,format!("{} fichier(s) à classer",a.shelf_pending),Message::Navigate(Page::DigitalInbox));
                if dossiers&&!a.compact_nav{
                    nav=nav.push(row![iced::widget::Space::new().width(14),item].width(Length::Fill));
                }else{nav=nav.push(item);}
            }
            continue;
        }
        if let Some(target)=group.destination(user.role,a.page){
            if group.label=="Atelier"{
                let kind=crate::app::NavGroup::Atelier;
                let open=a.nav_expanded&kind.bit()!=0&&!a.compact_nav;
                nav=nav.push(super::controls::navigation_group(group.label,group.icon,a.dark,group.contains(a.page),a.compact_nav,open,Message::ToggleNavGroup(kind)));
                if open{
                    for &(page,icon,label) in group.pages{
                        if crate::app::permissions::page_allowed(user.role,page){
                            let (selected,message)=if page==Page::Deliveries{(a.page==page&&a.filter!=crate::app::OrderFilter::Delivered,Message::ChooseWorkspace(crate::app::WorkspaceTab::Deliveries(false)))}else{(a.page==page,Message::Navigate(page))};
                            nav=nav.push(row![iced::widget::Space::new().width(14),super::controls::navigation(label,icon,a.dark,selected,false,message)].width(Length::Fill));
                            if page==Page::Deliveries{
                                nav=nav.push(row![iced::widget::Space::new().width(14),super::controls::navigation("Historique","history",a.dark,a.page==page&&a.filter==crate::app::OrderFilter::Delivered,false,Message::ChooseWorkspace(crate::app::WorkspaceTab::Deliveries(true)))].width(Length::Fill));
                            }
                        }
                    }
                }
            }else{
                nav=nav.push(super::controls::navigation(group.label,group.icon,a.dark,group.contains(a.page),a.compact_nav,Message::Navigate(target)));
            }
        }
    }
    let mut footer=column![].spacing(4).padding(8);
    for group in super::shell::BOTTOM{
        if let Some(target)=group.destination(user.role,a.page){footer=footer.push(super::controls::navigation(group.label,group.icon,a.dark,group.contains(a.page),a.compact_nav,Message::Navigate(target)));}
    }
    footer=footer.push(super::controls::navigation("Paramètres","settings",a.dark,matches!(a.page,Page::Settings|Page::Appearance|Page::Accounts|Page::Audit|Page::About),a.compact_nav,Message::Navigate(Page::Appearance)));
    footer=footer.push(super::controls::notification_navigation(a.dark,a.page==Page::Notifications,a.compact_nav,a.unread_notices));
    let profession=a.personnel.iter().find(|p|Some(p.id)==user.personnel_id).map(|p|p.specialty.as_str()).unwrap_or("");
    let profile=iced::widget::tooltip(iced::widget::button(crate::profiles::avatar(a.profile_photo.as_ref(),profession,user.role.key(),a.dark,28)).width(theme::ICON_TARGET).height(theme::ICON_TARGET).padding(4).style(theme::quiet).on_press(Message::Navigate(Page::MyAccount)),text("Mon compte").size(theme::CAPTION),iced::widget::tooltip::Position::Top).style(theme::panel);
    let logout=super::controls::icon_action("Déconnexion","logout",a.dark,Some(Message::Logout));
    if a.compact_nav{footer=footer.push(profile).push(logout);}else{
        footer=footer.push(iced::widget::rule::horizontal(1)).push(row![profile,column![text(user.display_name.as_deref().unwrap_or(&user.username)).size(13),text(user.role.label()).size(11)].spacing(1).width(Length::Fill),logout].spacing(3).align_y(iced::Alignment::Center));
    }
    let nav=container(column![container(header).padding(8),crate::ui::controls::vertical(nav).height(Length::FillPortion(1)),container(controls::vertical(footer).height(Length::Shrink)).max_height(380).height(Length::Shrink)].height(Length::Fill)).style(theme::sidebar).width(nav_width).height(Length::Fill);
    let choices=super::shell::workspace_choices(a,user.role);
    let settings_tab=crate::app::SettingsTab::current(a.page,a.settings_tab).filter(|tab|tab.allowed(user.role));
    let page_title=if a.page==Page::Deliveries&&a.filter==crate::app::OrderFilter::Delivered{"Historique"}else{settings_tab.map(|tab|tab.label()).or_else(||choices.as_ref().map(|(_,_,tab)|tab.label())).unwrap_or_else(||super::shell::page_title(a.page))};
    let workspace=||->Element<'_,Message>{
    let mut actions=row![].spacing(theme::SPACE).align_y(iced::Alignment::Center);
     actions=actions.push(super::controls::icon_action("Actualiser","refresh",a.dark,Some(Message::Refresh)));
    let page_header=super::controls::page_header(page_title,actions);
    let mut body=column![].spacing(theme::SECTION);
    body=match a.page {
        Page::Dossiers=>pages::workspace::dossiers(a,body),
        Page::DigitalInbox=>digital_inbox(a,body),
        Page::Home=>pages::workspace::home(a,body),
        Page::Agenda=>pages::workspace::agenda(a,body),
        Page::Dentists=>pages::workspace::dentists(a,body),
        Page::Orders=>pages::workspace::orders(a,body),
        Page::Production=>pages::workspace::production(a,body),
        Page::Deliveries=>pages::workspace::deliveries(a,body),
        Page::Personnel=>pages::management::personnel(a,body),
        Page::Stock=>pages::management::stock(a,body),
        Page::Prices=>pages::management::prices(a,body),
        Page::Expenses=>pages::management::expenses(a,body),
        Page::Statistics=>pages::management::statistics(a,body),
        Page::Invoices=>pages::management::invoices(a,body),
        Page::Payments=>pages::management::payments(a,body),
        Page::Catalogue=>pages::management::catalogue(a,body),
        Page::About=>pages::system::about(a,body,user),
        Page::Audit=>pages::system::audit(a,body),
        Page::Notifications=>pages::system::notifications(a,body),
        Page::MyAccount=>pages::system::my_account(a,body),
        Page::Accounts=>pages::system::accounts(a,body,user),
        Page::Settings=>pages::system::settings(a,body),
        Page::Appearance=>pages::system::appearance(a,body),
    };
    let contextual=matches!(a.page,Page::Dossiers|Page::Orders|Page::Production)&&(a.rx.editor.is_open()||a.order_metadata_edit.is_some());
    let mut content=column![].height(Length::Fill).width(Length::Fill);
    if a.page==Page::DigitalInbox{
        let destination=if crate::app::permissions::page_allowed(user.role,Page::Dossiers){Page::Dossiers}else{Page::Home};
        let shelf=column![row![crate::nav_icons::icon("inbox",a.dark,false),text(format!("À classer · {}",a.shelf_pending)).size(theme::HEADING).width(Length::Fill),controls::icon_action("Fermer le tiroir","close",a.dark,Some(Message::Navigate(destination)))].spacing(theme::SPACE).align_y(iced::Alignment::Center),controls::vertical(body.padding(theme::SPACE)).id(iced::widget::Id::new("inbox-file-list")).on_scroll(|v|Message::InboxListScrolled(v.absolute_offset().y)).height(Length::Fill)].spacing(theme::SPACE).padding(theme::PAGE_PADDING);
        let drawer=container(shelf).width(Length::Fill).height(Length::Fill).style(theme::panel);
        return container(drawer).padding(theme::PAGE_PADDING).width(Length::Fill).height(Length::Fill).into();
    }
    if !contextual{content=content.push(page_header);}
    let wide_settings=settings_tab.is_some()&&a.documents.pdf.is_none()&&(a.window_width-if a.compact_nav{64.0}else{208.0})>=760.0;
    let wide_workspace=choices.is_some()&&a.documents.pdf.is_none()&&(a.window_width-if a.compact_nav{64.0}else{208.0})>=760.0;
    if let Some(tab)=settings_tab.filter(|_|!wide_settings){content=content.push(super::shell::settings_navigation(a,user.role,tab,false));}
    if let Some((label,tabs,current))=choices.as_ref().filter(|_|!wide_workspace){content=content.push(super::shell::workspace_navigation(a,*label,tabs.clone(),*current,false));}
    content=content.push(super::touch_scroll::workspace(a.page,crate::ui::controls::vertical(body.padding([theme::SPACE,f32::from(theme::PAGE_PADDING)])).spacing(theme::SPACE).width(Length::Fill).height(Length::Fill)));
    let prescription_open=matches!(a.page,Page::Dossiers|Page::Orders|Page::Production)&&a.rx.editor.is_open()&&a.order_metadata_edit.is_none();
    if prescription_open{
        if !a.rx.cancel_confirm{content=content.push(iced::widget::rule::horizontal(1)).push(super::prescription::save_bar(a));}
    }else{
        if a.page==Page::Payments&&(a.billing.invoice_id.is_some()||a.billing.payment_customer.is_some()){
            content=content.push(iced::widget::rule::horizontal(1)).push(pages::management::payment_bar(a));
        }

    }
    if let Some((label,tabs,current))=choices.as_ref().filter(|_|wide_workspace){
        row![super::shell::workspace_navigation(a,*label,tabs.clone(),*current,true),content].height(Length::Fill).width(Length::Fill).into()
    }else if let Some(tab)=settings_tab.filter(|_|wide_settings){
        row![super::shell::settings_navigation(a,user.role,tab,true),content].height(Length::Fill).width(Length::Fill).into()
    }else{content.into()}
    };
    let main:Element<'_,Message>=if a.mesh_expanded&&a.digital_preview.as_ref().is_some_and(|(_,_,p)|p.mesh.is_some()){
        container(row![nav,container(mesh_controls(a)).padding(theme::PAGE_PADDING).width(Length::Fill).height(Length::Fill)].height(Length::Fill)).into()
    }else if let Some(pdf)=&a.documents.pdf{
        let right=||super::pdf_pane::pane(a,pdf);
        if pdf.expanded{
            container(row![nav,right()].height(Length::Fill)).into()
        }else{
            let split=iced::widget::pane_grid(&pdf.layout,|_,preview,_|{
                if *preview{iced::widget::pane_grid::Content::new(right())}else{iced::widget::pane_grid::Content::new(workspace())}
            }).spacing(5).on_resize(9,|e|Message::PdfResize(e.split,e.ratio)).width(Length::Fill).height(Length::Fill);
            container(row![nav,split].height(Length::Fill)).into()
        }
    }else{
        // Keep the workspace as the first child whether a preview is open
        // or closed. The selected file no longer inserts a card above rows.
        let preview=visible_digital_preview(a);
        let available=a.window_width-if a.compact_nav{64.0}else{208.0};
        let narrow=available<820.0;
        let expanded=preview.is_some_and(|(_,_,p,_)|p.bitmap_expanded)||narrow&&preview.is_some();
        let mut layout=row![].height(Length::Fill).width(Length::Fill);
        if !expanded{layout=layout.push(container(workspace()).width(Length::Fill).height(Length::Fill));}
        if let Some((owner,id,p,name))=preview{
            let pane=asset_preview_panel(a,owner,id,p,name);
            let width=if expanded{Length::Fill}else{Length::FillPortion(2)};
            layout=layout.push(container(pane).width(width).height(Length::Fill).padding(theme::SPACE).style(theme::panel));
        }else if let Some((_,owner,id))=a.digital_preview_job{
            if preview_name(a,owner,id).is_some()&&!narrow{
                layout=layout.push(container(text("Chargement de l’aperçu…")).center_x(Length::FillPortion(2)).center_y(Length::Fill).style(theme::panel));
            }
        }
        container(row![nav,layout].height(Length::Fill)).into()
    };
    if a.message.is_empty()||matches!(a.message.as_str(),"Connecté."|"Base locale prête."){return main;}
    let notification=container(row![container(controls::feedback(a.message.clone(),controls::legacy_feedback(&a.message),a.dark)).width(Length::Fill),controls::icon_action("Fermer le message","close",a.dark,Some(Message::DismissFeedback(a.feedback_token)))].spacing(theme::SPACE).align_y(iced::Alignment::Center).padding(theme::SPACE)).max_width(420).style(theme::floating_panel);
    // Use a floating notification at the top right, outside the fixed save bar.
    let overlay=container(notification).padding(theme::PAGE_PADDING).align_x(iced::alignment::Horizontal::Right).align_y(iced::alignment::Vertical::Top).width(Length::Fill).height(Length::Fill);
    iced::widget::stack![main,overlay].into()
}

fn login_view(a:&App)->Element<'_,Message>{
    use iced::widget::{button,checkbox};
    use super::controls::{self,ActionKind};
    let selected=a.remembered_accounts.iter().find(|i|Some(i.id)==a.selected_login);
    let heading=if a.setup{"Créer le premier administrateur".to_owned()}else if let Some(i)=selected{format!("Bonjour, {}",i.name)}else{"Connexion".to_owned()};
    let mut form=column![container(row![brand_mark(a.dark,64),text("Novalab").size(34)].spacing(12).align_y(iced::Alignment::Center)).center_x(Length::Fill),text(heading).size(theme::TITLE).width(Length::Fill).align_x(iced::alignment::Horizontal::Center)].spacing(14);
    if !a.setup&&!a.remembered_accounts.is_empty(){
        // Never put a Fill-width centering container inside a horizontal
        // scrollable: its unconstrained horizontal axis can resolve to infinity.
        // Use bounded rows in the existing vertical login scroll surface.
        let mut accounts=column![].spacing(theme::SPACE);
        for chunk in a.remembered_accounts.chunks(2){
            let mut tiles=row![].spacing(theme::SPACE).align_y(iced::Alignment::Center);
            for i in chunk{
                let chosen=Some(i.id)==a.selected_login;
                let tile=column![crate::profiles::avatar(i.photo.as_ref(),&i.profession,&i.role,a.dark,48),text(&i.name).size(theme::BODY).width(Length::Fill).align_x(iced::alignment::Horizontal::Center)].spacing(6).align_x(iced::Alignment::Center);
                tiles=tiles.push(button(tile).padding(10).width(128).style(move|t,s|theme::nav_button(t,s,chosen)).on_press(Message::SelectLogin(i.id)));
            }
            accounts=accounts.push(container(tiles.width(Length::Shrink)).center_x(Length::Fill));
        }
        form=form.push(accounts.width(Length::Fill));
    }
    if selected.is_none(){
        form=form.push(controls::labelled("Identifiant",controls::field("Votre identifiant",&a.login_name).on_input(Message::LoginName).on_submit(Message::FocusTab(false))));
    }
    form=form.push(controls::labelled("Mot de passe",controls::field("Votre mot de passe",&a.password).secure(true).on_input(Message::Password).on_submit(if a.setup{Message::FocusTab(false)}else{Message::Login})));
    if a.setup{form=form.push(controls::labelled("Confirmer le mot de passe",controls::field("Confirmer",&a.confirm).secure(true).on_input(Message::Confirm).on_submit(Message::Login)));}
    if selected.is_none(){form=form.push(checkbox(a.remember_login).label("Mémoriser mon compte sur cet appareil").on_toggle(Message::RememberLogin));}
    let ready=a.path.is_some()&&!a.login_name.trim().is_empty()&&!a.password.is_empty()&&(!a.setup||a.password==a.confirm);
    form=form.push(controls::action_kind(if a.setup{"Créer le compte"}else{"Se connecter"},"login",a.dark,ActionKind::Primary).width(Length::Fill).on_press_maybe(ready.then_some(Message::Login)));
    if let Some(i)=selected{
        form=form.push(container(column![button(text("Utiliser un autre compte").size(theme::CAPTION)).style(theme::quiet).on_press(Message::OtherLogin),button(text("Oublier ce compte").size(theme::CAPTION)).style(theme::quiet).on_press(Message::ForgetLogin(i.id))].spacing(4).align_x(iced::Alignment::Center)).center_x(Length::Fill));
    }
    if !a.message.is_empty()&&a.message!="Base locale prête."{form=form.push(controls::feedback(a.message.clone(),controls::legacy_feedback(&a.message),a.dark));}
    container(crate::ui::controls::vertical(container(container(form.padding(24)).width(Length::Fill).max_width(480).style(theme::panel)).center_x(Length::Fill).padding(16)).height(Length::Shrink)).center_x(Length::Fill).center_y(Length::Fill).into()
}

/// Theme-sensitive brand mark, cached by the shared vector renderer.
pub(crate) fn brand_mark(dark:bool,size:u16)->Element<'static,Message>{
    iced::widget::image(crate::raster_icons::handle(&crate::brand::svg(dark),192,192)).width(u32::from(size)).height(u32::from(size)).into()
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
struct InboxFilter(Option<crate::database::AssetCategory>);
impl std::fmt::Display for InboxFilter{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{match self.0{Some(c)=>write!(f,"{c}"),None=>f.write_str("Toutes les catégories")}}
}
pub(super) fn file_icon<'a>(glyph:crate::integrations::file_recognition::FileGlyph,dark:bool)->Element<'a,Message>{
    let hex=theme::art_color(dark);let n=u32::from_str_radix(hex.trim_start_matches('#'),16).unwrap_or(0x808080);
    let svg=crate::integrations::file_art::svg_for_theme(glyph,[(n>>16) as u8,(n>>8) as u8,n as u8],dark);
    iced::widget::image(crate::raster_icons::handle(&svg,80,80)).width(40).height(40).into()
}
pub(super) fn name_glyph(name:&str)->crate::integrations::file_recognition::FileGlyph{
    let ext=std::path::Path::new(name).extension().and_then(|e|e.to_str()).unwrap_or("");
    use crate::integrations::file_recognition as r;
    r::inspect(ext,&[],0).map(|p|p.glyph).unwrap_or(r::FileGlyph::Generic)
}
fn digital_target_selector(a:&App)->Element<'_,Message>{
    let mut list=column![].spacing(3);
    let mut previous=None;
    for target in &a.digital_targets{
        if previous!=Some(target.order){list=list.push(text(target.label.lines().next().unwrap_or("Commande")).size(theme::CAPTION));previous=Some(target.order);}
        let selected=a.digital_target.as_ref()==Some(target);
        list=list.push(button(text(&target.label).size(theme::BODY).width(Length::Fill))
            .width(Length::Fill).style(if selected{theme::primary}else{theme::secondary})
            .on_press(Message::ChooseDigitalTarget(target.clone())));
    }
    let result=if a.digital_target_job.is_some(){"Recherche en cours…"}else if a.digital_targets.is_empty(){"Aucune destination trouvée"}else if a.digital_target_query.is_empty(){"Commandes récentes"}else{"Résultats de recherche"};
    column![controls::field("Patient, référence, dentiste, matériau ou dent FDI",&a.digital_target_query).on_input(Message::DigitalTargetSearch).on_submit(Message::SearchDigitalTargets),
        row![button("Rechercher").on_press(Message::SearchDigitalTargets),button("Précédent").on_press_maybe((a.digital_target_page>0).then_some(Message::DigitalTargetPage(false))),button("Suivant").on_press_maybe(a.digital_target_more.then_some(Message::DigitalTargetPage(true)))].spacing(theme::SPACE),
        text(format!("{result} · Alt + ↑/↓ pour sélectionner")).size(theme::CAPTION),iced::widget::scrollable(list).height(Length::Fixed(240.0))]
        .spacing(theme::SPACE).into()
}
fn digital_inbox<'a>(a:&'a App,mut body:iced::widget::Column<'a,Message>)->iced::widget::Column<'a,Message>{
    use crate::database::AssetCategory;
    let mut filters=vec![InboxFilter(None)];filters.extend(AssetCategory::ALL.into_iter().map(|c|InboxFilter(Some(c))));
    body=body.push(text(if a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin){"Déposez ici les fichiers à classer. Tous les fichiers importés en attente d’association."}else{"Déposez ici vos fichiers à classer. Vos fichiers importés en attente d’association."}).size(theme::BODY))
        .push(controls::field("Rechercher par nom de fichier",&a.digital_query).on_input(Message::DigitalInboxSearch))
        .push(iced::widget::pick_list(filters,Some(InboxFilter(a.digital_filter)),|v|Message::DigitalInboxFilter(v.0)))
        .push(text(format!("{} fichier(s)",a.digital_total)).size(theme::CAPTION));
    if let Some(asset)=a.digital_selected.and_then(|id|a.digital_assets.iter().find(|f|f.id==id)){
        let form=column![text("Associer à une commande").size(theme::HEADING),text(&asset.original_name),digital_target_selector(a),text("Vérifiez le patient, la commande et la prothèse avant confirmation. Le fichier original reste inchangé.").size(theme::CAPTION),row![controls::action_kind("Annuler","close",a.dark,controls::ActionKind::Secondary).on_press(Message::CancelDigitalLink),controls::action_kind("Confirmer l’association","check",a.dark,controls::ActionKind::Primary).on_press_maybe(a.digital_target.is_some().then_some(Message::ConfirmDigitalLink))].spacing(theme::SPACE)].spacing(theme::SPACE);
        body=body.push(container(form.padding(theme::PAGE_PADDING)).width(Length::Fill).style(theme::card));
    }
    if a.digital_assets.is_empty(){
        body=body.push(container(column![text("Aucun fichier à afficher").size(theme::HEADING),text("Déposez des fichiers dans Novalab ou modifiez les filtres.").size(theme::BODY)].spacing(theme::SPACE).padding(theme::PAGE_PADDING)).width(Length::Fill).style(theme::panel));
    }
    for asset in &a.digital_assets{
        let size=if asset.bytes>=1024*1024{format!("{:.1} Mio",asset.bytes as f64/1048576.0)}else{format!("{:.1} Kio",asset.bytes as f64/1024.0)};
        let id=asset.id;
        let category=AssetCategory::from_key(&asset.category).unwrap_or(AssetCategory::Unclassified);
        body=body.push(container(column![row![file_icon(name_glyph(&asset.original_name),a.dark),text(&asset.original_name).size(theme::BODY).width(Length::Fill)].align_y(iced::Alignment::Center),
            text(format!("#{id} · {size} · {}",asset.imported_at)).size(theme::CAPTION),
            iced::widget::pick_list(AssetCategory::ALL.to_vec(),Some(category),move|c|Message::ClassifyInboxAsset(id,c)),row![controls::action_kind("Aperçu","open",a.dark,controls::ActionKind::Secondary).on_press_maybe(a.digital_preview_job.is_none().then_some(Message::PreviewDigitalAsset(id))),controls::action_kind("Associer…","link",a.dark,controls::ActionKind::Secondary).on_press(Message::SelectDigitalAsset(id))].spacing(theme::SPACE)].spacing(theme::SPACE).padding(theme::PAGE_PADDING)).width(Length::Fill).style(theme::card));
    }
    if a.digital_total>50{body=body.push(row![
        controls::action_kind("Précédent","back",a.dark,controls::ActionKind::Secondary).on_press_maybe((a.digital_offset>0).then_some(Message::DigitalInboxPage(false))),
        text(format!("{}–{} / {}",a.digital_offset+1,a.digital_offset+a.digital_assets.len(),a.digital_total)),
        controls::action_kind("Suivant","forward",a.dark,controls::ActionKind::Secondary).on_press_maybe((a.digital_offset+50<a.digital_total).then_some(Message::DigitalInboxPage(true)))].spacing(theme::SPACE).align_y(iced::Alignment::Center));}
    body
}

/// Shared imported PDF/photo surface. No generated invoice/label actions.
pub(crate) fn digital_bitmap_preview<'a>(a:&'a App,order:Option<i64>,id:i64,p:&'a crate::digital_storage::AssetPreview)->Element<'a,Message>{
    let Some(bitmap)=p.image.as_ref()else{return column![].into();};
    let mut tools=row![
        controls::icon_action("Ajuster à la fenêtre","fit_page",a.dark,Some(Message::DigitalBitmapFit(order,id,false))),
        controls::icon_action("Pixels de rendu sans ajustement","expand",a.dark,Some(Message::DigitalBitmapFit(order,id,true))),
    ].spacing(6).align_y(iced::Alignment::Center);
    if let Some(pdf)=p.pdf.as_ref(){
        let idle=a.digital_preview_job.is_none();
        tools=tools.push(controls::icon_action("Page précédente","back",a.dark,(idle&&pdf.step(-1).is_some()).then_some(Message::DigitalPdfStep(order,id,-1))))
            .push(text(if idle{format!("{} / {}",pdf.page+1,pdf.count)}else{"Chargement…".into()}).size(theme::CAPTION))
            .push(controls::icon_action("Page suivante","forward",a.dark,(idle&&pdf.step(1).is_some()).then_some(Message::DigitalPdfStep(order,id,1))));
    }
    let surface:Element<'a,Message>=iced::widget::image::viewer(bitmap.clone()).width(Length::Fill).height(Length::Fill)
        .content_fit(if p.bitmap_actual{iced::ContentFit::None}else{iced::ContentFit::Contain}).min_scale(0.25).max_scale(8.0).into();
    // iced 0.14 keyed columns require Copy + PartialEq. Each accepted frame
    // and fit/reset action carries a fresh numeric epoch.
    let key=(order,id,p.bitmap_epoch);
    column![tools,iced::widget::keyed_column([(key,surface)]).width(Length::Fill).height(Length::Fill)].spacing(6).height(Length::Fill).into()
}

fn preview_name(a:&App,owner:Option<i64>,id:i64)->Option<&str>{
    if !a.account.as_ref().is_some_and(|u|crate::app::permissions::page_allowed(u.role,a.page)){return None;}
    match owner{
        None if a.page==Page::DigitalInbox=>a.digital_assets.iter().find(|f|f.id==id).map(|f|f.original_name.as_str()),
        Some(order) if a.digital_order==Some(order)&&matches!(a.page,Page::Orders|Page::Dossiers|Page::Production|Page::Deliveries)
            &&(if a.page==Page::Production{a.production.order}else{a.inspected_order})==Some(order)=>
            a.digital_linked.iter().find(|f|f.id==id).map(|f|f.name.as_str()),
        _=>None,
    }
}
fn visible_digital_preview(a:&App)->Option<(Option<i64>,i64,&crate::digital_storage::AssetPreview,&str)>{
    let (owner,id,p)=a.digital_preview.as_ref()?;
    Some((*owner,*id,p,preview_name(a,*owner,*id)?))
}
fn asset_preview_panel<'a>(a:&'a App,owner:Option<i64>,id:i64,p:&'a crate::digital_storage::AssetPreview,name:&'a str)->Element<'a,Message>{
    let mut header=row![file_icon(p.glyph,a.dark),text(name).size(theme::BODY).width(Length::Fill)].spacing(6).align_y(iced::Alignment::Center);
    if p.image.is_some(){
        header=header.push(controls::icon_action(if p.bitmap_expanded{"Réduire l’aperçu"}else{"Agrandir l’aperçu"},"expand",a.dark,Some(Message::DigitalBitmapExpand(owner,id))));
    }
    header=header.push(controls::icon_action("Fermer l’aperçu","close",a.dark,Some(Message::CloseDigitalPreview)));
    let mut body=column![header,text(&p.detail).size(theme::CAPTION)].spacing(6).width(Length::Fill).height(Length::Fill);
    if p.mesh.is_some(){body=body.push(controls::vertical(mesh_controls(a)).height(Length::Fill));}
    else if p.image.is_some(){body=body.push(digital_bitmap_preview(a,owner,id,p));}
    body.into()
}
