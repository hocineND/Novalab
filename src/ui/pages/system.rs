use crate::{App,Message,database,auth::Role};
use iced::{Length,widget::{Column,button,row,text,column,container}};
use super::super::{controls::{self,ActionKind},theme,components::management_panel};

pub(crate) fn about<'a>(a:&'a App,mut body:Column<'a,Message>,user:&'a crate::auth::Account)->Column<'a,Message>{
            if a.settings_tab!=crate::app::SettingsTab::Updates{
                return body.push(row![super::super::view::brand_mark(a.dark,64),text("Novalab").size(34)].spacing(12).align_y(iced::Alignment::Center))
                .push(text(format!("Version {}",env!("CARGO_PKG_VERSION"))).size(20))
                .push(text("Windows x64 • Rust • Iced • SQLite"))
                .push(text("Prototype — données fictives uniquement"))
                .push(crate::ui::controls::action("Consulter les versions GitHub","open",a.dark,false).on_press(Message::OpenReleases));
            }
            if user.role==Role::Admin{
                body=body.push(text("Mises à jour").size(23)).push(text(format!("Build installé : {}",crate::updates::BUILD)))
                    .push(iced::widget::toggler(a.update_dev).size(20).text_size(14).spacing(10).label("Recevoir les versions de développement").on_toggle_maybe((!a.update_busy).then_some(Message::UpdateChannel)))
                    .push(text(if a.update_dev{"Canal : stable + développement — préférence conservée après mise à jour."}else{"Canal : stable — préférence conservée après mise à jour."}).size(13))
                    .push(crate::ui::controls::action("Rechercher les mises à jour","refresh",a.dark,false).on_press_maybe((!a.update_busy).then_some(Message::CheckUpdates)))
                    .push(text(&a.update_status));
                if let Some(v)=&a.update_available{body=body.push(text(format!("{} · {:.1} Mio",v.tag,v.size as f64/1048576.0)));if a.update_downloaded.is_none(){body=body.push(crate::ui::controls::action("Télécharger et vérifier","download",a.dark,false).on_press_maybe((!a.update_busy).then_some(Message::DownloadUpdate)));}}
                if a.update_downloaded.is_some(){body=body.push(text("SHA-256 vérifié. Sauvegarde complète obligatoire avant installation. Fermez les autres instances et les logiciels CAD/CAM. Une installation reconnue est mise à jour sans assistant puis relancée ; une copie portable conserve l’assistant normal. Installateur non signé.")).push(crate::ui::controls::action("Installer la mise à jour","check",a.dark,false).on_press_maybe((!a.update_busy).then_some(Message::InstallUpdate)));}
                body=body.push(iced::widget::rule::horizontal(1)).push(button(if a.update_advanced{"− Paramètres avancés"}else{"+ Paramètres avancés (jeton GitHub, SHA-256)"}).style(crate::ui::theme::quiet).on_press(Message::ToggleUpdateAdvanced));
                if a.update_advanced{
                    body=body.push(text("Dépôt public : aucun jeton requis. Jeton facultatif (Contents en lecture seule) pour augmenter le quota API GitHub.").size(13))
                    .push(crate::ui::controls::field("Jeton GitHub", &a.update_token).secure(true).on_input(Message::UpdateToken))
                    .push(row![crate::ui::controls::action("Enregistrer le jeton","save",a.dark,false).on_press_maybe((!a.update_busy&&!a.update_token.is_empty()).then_some(Message::StoreUpdateToken)),crate::ui::controls::action("Oublier le jeton","trash",a.dark,false).on_press_maybe((!a.update_busy).then_some(Message::ForgetUpdateToken))].spacing(8))
                    .push(text("Vérifier un installateur téléchargé").size(20))
                    .push(text("Copier le SHA-256 depuis la publication GitHub authentifiée. Une somme identique ne remplace pas une signature numérique."))
                    .push(crate::ui::controls::field("Chemin de l’installateur",&a.update_file).on_input(Message::UpdateFile))
                    .push(crate::ui::controls::field("SHA-256 attendu",&a.update_hash).on_input(Message::UpdateHash))
                    .push(crate::ui::controls::action("Vérifier le fichier","check",a.dark,false).on_press(Message::VerifyUpdate));
                }
            }
    body
}

pub(crate) fn audit<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
            body=body.push(text("200 dernières opérations").size(20)).push(crate::ui::controls::action("Actualiser","refresh",a.dark,false).on_press(Message::Refresh));
            for entry in &a.audit_entries{body=body.push(text(entry).size(14));}
    body
}

pub(crate) fn my_account<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    let Some(user)=a.account.as_ref() else{return body;};
    let profession=a.personnel.iter().find(|p|Some(p.id)==user.personnel_id).map(|p|p.specialty.as_str()).unwrap_or("");
    body=body.push(management_panel(column![
        row![crate::profiles::avatar(a.profile_photo.as_ref(),profession,user.role.key(),a.dark,64),
            column![text(user.display_name.as_deref().unwrap_or(&user.username)).size(theme::TITLE),
                text(if profession.is_empty(){"Fonction non renseignée"}else{profession}).size(theme::BODY),
                text(format!("Accès : {}",user.role.label())).size(theme::CAPTION)].spacing(4)
        ].spacing(theme::SECTION).align_y(iced::Alignment::Center),
        iced::widget::rule::horizontal(1),
        text(format!("Identifiant : {}",user.username)).size(theme::BODY),
        row![controls::action("Choisir une photo","upload",a.dark,false).on_press(Message::ChooseProfilePhoto),
            controls::action("Retirer la photo","trash",a.dark,false).on_press_maybe(a.profile_photo.is_some().then_some(Message::RemoveProfilePhoto))].spacing(theme::SPACE),
        text(if user.role==Role::Admin{"Vous pouvez corriger votre identité professionnelle. Les droits d’accès restent indépendants."}else{"Le nom et la fonction nécessitent une validation. Les droits d’accès sont indépendants."}).size(theme::CAPTION)
    ]));
    let mut contact=column![text("Coordonnées personnelles").size(theme::HEADING),text("Facultatives. Modifiez ou effacez vos propres coordonnées.").size(theme::CAPTION)];
    if let Some(saved)=&a.profile_saved{
        let changed=a.profile_email.trim()!=saved.email||a.profile_phone.trim()!=saved.phone;
        contact=contact.push(controls::labelled("Adresse e-mail",controls::field("exemple@domaine.dz",&a.profile_email).on_input(Message::ProfileEmail)))
            .push(controls::labelled("Téléphone",controls::field("+213…",&a.profile_phone).on_input(Message::ProfilePhone)))
            .push(controls::save_actions(a.dark,Some(("Annuler",changed.then_some(Message::CancelProfileContact))),"Enregistrer",changed.then_some(Message::SaveProfileContact)));
    }else{
        contact=contact.push(text("Coordonnées indisponibles.").size(theme::BODY)).push(controls::action("Actualiser","refresh",a.dark,false).on_press(Message::Refresh));
    }
    body=body.push(management_panel(contact));
    let pending=a.own_requests.iter().any(|r|r.status=="pending");
    let admin=user.role==Role::Admin;
    let mut identity=column![text("Modification d’identité").size(theme::HEADING),text(if admin{"Les modifications administratives sont enregistrées directement dans le journal d’audit."}else{"Seuls les champs renseignés seront modifiés après validation par un administrateur."}).size(theme::CAPTION)];
    if user.personnel_id.is_none()&&!admin{identity=identity.push(text("Demandez à un administrateur d’associer votre compte à un membre de l’équipe."));}
    else if pending&&!admin{identity=identity.push(text("Une demande est en attente de validation."));}
    else{
        if admin&&user.personnel_id.is_none(){identity=identity.push(text("Renseignez les deux champs pour créer votre identité professionnelle.").size(theme::CAPTION));}
        if admin&&pending{identity=identity.push(text("L’ancienne demande en attente sera remplacée par cette correction directe.").size(theme::CAPTION));}
        identity=identity.push(controls::labelled("Nouveau nom complet",controls::field("Laisser vide pour conserver le nom",&a.identity_name).on_input(Message::IdentityName)))
            .push(controls::labelled("Nouvelle fonction professionnelle",controls::field("Laisser vide pour conserver la fonction",&a.identity_function).on_input(Message::IdentityFunction)))
            .push(controls::action_kind(if admin{"Enregistrer l’identité"}else{"Envoyer la demande"},"check",a.dark,ActionKind::Primary).on_press_maybe((if admin&&user.personnel_id.is_none(){!a.identity_name.trim().is_empty()&&!a.identity_function.trim().is_empty()}else{!a.identity_name.trim().is_empty()||!a.identity_function.trim().is_empty()}).then_some(Message::SubmitIdentity)));
    }
    for r in &a.own_requests{
        let status=match r.status.as_str(){"pending"=>"En attente","approved"=>"Acceptée",_=>"Refusée"};
        identity=identity.push(iced::widget::rule::horizontal(1)).push(text(format!("#{0} · {status} · {1}",r.id,r.created)).size(theme::CAPTION));
        if let Some(name)=&r.new_name{identity=identity.push(text(format!("Nom : {} → {name}",r.old_name)));}
        if let Some(function)=&r.new_function{identity=identity.push(text(format!("Fonction : {} → {function}",r.old_function)));}
        if !r.decision_note.is_empty(){identity=identity.push(text(&r.decision_note).size(theme::CAPTION));}
    }
    body=body.push(management_panel(identity));
    let password=column![text("Sécurité").size(theme::HEADING),text("Modifier mon mot de passe").size(theme::BODY),
        controls::labelled("Mot de passe actuel",controls::field("",&a.old_password).secure(true).on_input(Message::OldPassword).on_submit(Message::FocusTab(false))),
        controls::labelled("Nouveau mot de passe (12 caractères minimum)",controls::field("",&a.change_password).secure(true).on_input(Message::ChangePassword).on_submit(Message::FocusTab(false))),
        controls::labelled("Confirmer le mot de passe",controls::field("",&a.change_confirm).secure(true).on_input(Message::ChangeConfirm).on_submit(Message::SavePassword)),
        controls::action_kind("Enregistrer le mot de passe","save",a.dark,ActionKind::Primary).on_press_maybe((!a.old_password.is_empty()&&a.change_password.chars().count()>=12&&a.change_password==a.change_confirm).then_some(Message::SavePassword))
    ];
    body.push(management_panel(password))
}

pub(crate) fn accounts<'a>(a:&'a App,mut body:Column<'a,Message>,user:&'a crate::auth::Account)->Column<'a,Message>{
            #[derive(Clone,Debug,PartialEq,Eq)]
            enum PersonChoice{New,Existing(i64,String)}
            impl std::fmt::Display for PersonChoice{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{match self{Self::New=>f.write_str("Nouveau membre"),Self::Existing(_,s)=>f.write_str(s)}}}
            #[derive(Clone,Debug,PartialEq,Eq)]
            enum FunctionChoice{Named(String),Custom}
            impl std::fmt::Display for FunctionChoice{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{match self{Self::Named(s)=>f.write_str(s),Self::Custom=>f.write_str("Autre…")}}}
            let mut people=vec![PersonChoice::New];
            people.extend(a.personnel.iter().filter(|p|p.active&&!a.accounts.iter().any(|u|u.personnel_id==Some(p.id))).map(|p|PersonChoice::Existing(p.id,format!("{} · #{}",p.name,p.id))));
            let selected_person=match a.new_personnel{None=>Some(PersonChoice::New),Some(id)=>people.iter().find(|p|matches!(p,PersonChoice::Existing(i,_) if *i==id)).cloned()};
            let existing=a.new_personnel.and_then(|id|a.personnel.iter().find(|p|p.id==id));
            let profession=existing.map(|p|p.specialty.as_str()).unwrap_or(&a.new_function);
            let mut form=column![
                text("Nouveau compte").size(theme::HEADING),
                row![crate::profession_icons::staff(profession,a.dark,56),column![text("Identité professionnelle"),text("La fonction détermine le pictogramme, pas les droits d’accès.").size(theme::CAPTION)].spacing(4)].spacing(theme::SPACE).align_y(iced::Alignment::Center),
                controls::labelled("Membre de l’équipe",iced::widget::pick_list(people,selected_person.clone(),|choice|Message::NewPersonnel(match choice{PersonChoice::New=>None,PersonChoice::Existing(id,_)=>Some(id)})).placeholder("Choisir un membre").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown))
            ].spacing(theme::SPACE);
            if a.new_personnel.is_none(){
                form=form.push(row![
                    controls::labelled("Prénom",controls::field("",&a.new_first).on_input(Message::NewFirst)),
                    controls::labelled("Nom",controls::field("",&a.new_last).on_input(Message::NewLast))
                ].spacing(theme::SPACE));
                let mut functions:Vec<FunctionChoice>=database::merge_reference(&a.catalog.dental_references,database::STAFF_FUNCTION_CATEGORY,&[]).into_iter().map(FunctionChoice::Named).collect();
                functions.push(FunctionChoice::Custom);
                let selected=if a.new_function_custom{Some(FunctionChoice::Custom)}else{functions.iter().find(|f|matches!(f,FunctionChoice::Named(s) if s==&a.new_function)).cloned()};
                form=form.push(controls::labelled("Fonction professionnelle",iced::widget::pick_list(functions,selected,|choice|Message::NewFunction(match choice{FunctionChoice::Named(s)=>Some(s),FunctionChoice::Custom=>None})).placeholder("Choisir une fonction").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)));
                if a.new_function_custom{form=form.push(controls::labelled("Préciser la fonction",controls::field("",&a.new_function).on_input(Message::NewCustomFunction)));}
            }else if let Some(p)=existing{
                form=form.push(text(format!("{} — {}",p.name,p.specialty)).size(theme::BODY));
            }
            form=form.push(iced::widget::rule::horizontal(1)).push(text("Droits d’accès").size(theme::BODY));
            for r in [Role::Admin,Role::Secretary,Role::Technician]{form=form.push(iced::widget::radio(r.label(),r,a.new_role,Message::NewRole).size(18).text_size(14));}
            form=form.push(controls::labelled("Identifiant",controls::field("",&a.new_name).on_input(Message::NewName).on_submit(Message::FocusTab(false))))
                .push(controls::labelled("Mot de passe initial (12 caractères minimum)",controls::field("",&a.new_password).secure(true).on_input(Message::NewPassword).on_submit(Message::FocusTab(false))))
                .push(controls::labelled("Confirmer le mot de passe",controls::field("",&a.new_password_confirm).secure(true).on_input(Message::NewPasswordConfirm)));
            let identity_ready=if a.new_personnel.is_some(){selected_person.is_some()}else{!a.new_first.trim().is_empty()&&!a.new_last.trim().is_empty()&&!a.new_function.trim().is_empty()};
            let ready=identity_ready&&a.new_role.is_some()&&!a.new_name.trim().is_empty()&&a.new_password.chars().count()>=12&&a.new_password==a.new_password_confirm;
            form=form.push(row![
                controls::action_kind("Créer le compte","add",a.dark,ActionKind::Primary).on_press_maybe(ready.then_some(Message::CreateAccount)),
                controls::action("Annuler","close",a.dark,false).on_press(Message::CancelNewAccount)
            ].spacing(theme::SPACE));
            body=body.push(management_panel(form)).push(text("Comptes existants").size(theme::HEADING));
            for u in &a.accounts{let mut identity=iced::widget::column![text(format!("{} — {} — {}",u.username,u.role.label(),if u.active{"Actif"}else{"Inactif"})),text(u.display_name.as_deref().unwrap_or("Sans membre associé")).size(12)].width(Length::Fill);
                if u.personnel_id.is_none(){let choices:Vec<String>=a.personnel.iter().filter(|p|!a.accounts.iter().any(|other|other.personnel_id==Some(p.id))).map(|p|format!("{} · #{}",p.name,p.id)).collect();let account=u.id;if !choices.is_empty(){identity=identity.push(iced::widget::pick_list(choices,None::<String>,move|s:String|Message::LinkPersonnel(account,s.rsplit_once(" · #").and_then(|(_,id)|id.parse().ok()).unwrap_or(0))).placeholder("Associer un membre existant"));}}
                let profession=a.personnel.iter().find(|p|Some(p.id)==u.personnel_id).map(|p|p.specialty.as_str()).unwrap_or("");
                let expanded=a.expanded_registry==Some(u.id);
                let mut card=super::super::components::registry_header(row![crate::profession_icons::account(profession,u.role.key(),a.dark,40),column![text(u.display_name.as_deref().unwrap_or(&u.username)),text(format!("{} · {}",u.role.label(),if u.active{"Actif"}else{"Inactif"})).size(theme::CAPTION)].width(Length::Fill)],expanded,a.dark,Some(Message::ToggleRegistry(u.id)));
                if expanded{card=card.push(iced::widget::rule::horizontal(1)).push(identity);if u.id!=user.id{card=card.push(button(if u.active{"Désactiver"}else{"Réactiver"}).style(theme::secondary).on_press(Message::AccountActive(u.id,!u.active)));}}
                body=body.push(super::super::components::registry_panel(card));}
    body
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum MoneyDisplay{Dinar,Centime,Both}
impl MoneyDisplay{
    fn key(self)->&'static str{match self{Self::Dinar=>"dzd",Self::Centime=>"centimes",Self::Both=>"both"}}
}
impl std::fmt::Display for MoneyDisplay{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(match self{Self::Dinar=>"Dinars uniquement",Self::Centime=>"Centimes uniquement",Self::Both=>"Dinars + centimes"})}
}
#[derive(Debug,Clone,PartialEq,Eq)]
struct TechnicianChoice{id:i64,label:String}
impl std::fmt::Display for TechnicianChoice{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.label)}
}
pub(crate) fn settings<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use crate::app::SettingsTab;
    match a.settings_tab{
        SettingsTab::Integrations=>{
    let available=a.cad_discovery_job.is_none()&&a.dentaldb_review_job.is_none();
    let mut cad=column![
        controls::action_kind(if a.cad_discovery_job.is_some(){"Détection en cours…"}else{"Détecter les logiciels installés"},"refresh",a.dark,ActionKind::Primary).on_press_maybe(available.then_some(Message::DiscoverCadApps)),
        controls::action_kind("Choisir un exécutable…","folder",a.dark,ActionKind::Secondary).on_press_maybe(available.then_some(Message::ChooseCadExecutable))
    ].spacing(theme::SPACE);
    cad=cad.push(text(format!("{} logiciel(s) détecté(s)",a.cad_apps.len())).size(theme::HEADING));
    if !a.cad_discovery_done && a.cad_apps.is_empty(){
        cad=cad.push(text("Lancez une recherche pour identifier les logiciels de ce poste.").size(theme::CAPTION));
    }
    for (index,app) in a.cad_apps.iter().enumerate(){
        cad=cad.push(column![
            text(format!("{} — Détecté",app.candidate.product.label())).size(theme::BODY),
            text(format!("Version : {} · {}",app.version.map(|v|v.to_string()).unwrap_or_else(||"Non déterminée".into()),app.profile.label())).size(theme::CAPTION),
            text(app.candidate.executable.display().to_string()).size(theme::CAPTION)
        ].spacing(3));
        if app.candidate.product.pilot_only(){
            cad=cad.push(text("Installation candidate — compatibilité et lancement à vérifier.").size(theme::CAPTION));
        }else if app.candidate.product==crate::integrations::discovery::Product::DentalCad{
            cad=cad.push(text("Ouvrir DentalCAD depuis DentalDB avec un projet compatible.").size(theme::CAPTION));
        }else{
            cad=cad.push(controls::action_kind("Ouvrir le logiciel","forward",a.dark,ActionKind::Secondary).on_press_maybe((available&&a.cad_launch_pending.is_none()).then_some(Message::RequestCadLaunch(index))));
        }
        if matches!(app.candidate.product,crate::integrations::discovery::Product::DentalDb|crate::integrations::discovery::Product::DentalCad){cad=cad.push(controls::action_kind("Examiner la configuration","settings",a.dark,ActionKind::Secondary).on_press_maybe(available.then_some(Message::InspectCadConfiguration(index))));}
    }
    if let Some(app)=&a.cad_launch_pending{
        cad=cad.push(iced::widget::container(column![
            text(format!("Ouvrir {} ?",app.candidate.product.label())).size(theme::HEADING),
            text(app.candidate.executable.display().to_string()).size(theme::CAPTION),
            text("Vérifiez que ce logiciel provient de votre installation de confiance. Aucun dossier patient ni argument de projet ne sera transmis.").size(theme::BODY),
            row![controls::action_kind("Annuler","close",a.dark,ActionKind::Secondary).on_press(Message::CancelCadLaunch),
                 controls::action_kind("Ouvrir","forward",a.dark,ActionKind::Primary).on_press_maybe(available.then_some(Message::ConfirmCadLaunch))].spacing(theme::SPACE)
        ].spacing(theme::SPACE)).padding(theme::PAGE_PADDING).width(iced::Length::Fill).style(theme::panel));
    }
    if let Some(report)=&a.cad_configuration{
        let mut detail=column![text(format!("Configuration — {}",report.application)).size(theme::HEADING)].spacing(theme::SPACE);
        for (name,status) in report.files.iter().chain(report.settings.iter()){detail=detail.push(text(format!("{name} : {status}")).size(theme::CAPTION));}
        if !report.actions.is_empty(){detail=detail.push(text("Commandes externes déclarées").size(theme::BODY));}
        for (name,status) in &report.actions{detail=detail.push(text(format!("{name} · {status}")).size(theme::CAPTION));}
        for warning in &report.warnings{detail=detail.push(text(warning).size(theme::CAPTION));}
        cad=cad.push(iced::widget::container(detail).padding(theme::PAGE_PADDING).width(iced::Length::Fill).style(theme::panel));
    }
    if a.cad_discovery_done&&a.cad_apps.is_empty(){cad=cad.push(text("Aucun logiciel reconnu dans les emplacements examinés. Utilisez la sélection manuelle.").size(theme::CAPTION));}
    if a.cad_discovery_partial||a.cad_discovery_unavailable>0{cad=cad.push(text("Certains emplacements n’ont pas été examinés ; la détection n’est pas exhaustive.").size(theme::CAPTION));}
    if !a.cad_discovery_error.is_empty(){cad=cad.push(text(&a.cad_discovery_error).size(theme::CAPTION));}
    if a.cad_discovery_done||!a.cad_apps.is_empty(){cad=cad.push(controls::action_kind("Effacer les résultats","close",a.dark,ActionKind::Quiet).on_press(Message::ClearCadApps));}
    let mut planned=column![text("Autres logiciels du laboratoire").size(theme::HEADING)].spacing(theme::SPACE);
    for (group,names) in [
        ("CAO / visualisation", &["3Shape 3D Viewer","B4D"][..]),
        ("FAO / fabrication", &["Ceramill Match 2","Ceramill Motion","Anycubic Photon Workshop"][..])
    ] {
        planned=planned.push(text(group).size(theme::CAPTION));
        for name in names {
            let found=a.cad_apps.iter().any(|app|app.candidate.product.label()==*name);
            planned=planned.push(row![text(*name).width(Length::Fill),text(if found{"Détecté — à vérifier"}else if a.cad_discovery_done{"Non détecté"}else{"Recherche à lancer"}).size(theme::CAPTION)].spacing(theme::SPACE));
        }
    }
    cad=cad.push(management_panel(planned));
    body=body.push(setting_card("Intégrations — logiciels installés","Recherche locale à la demande. Une détection ne confirme pas la compatibilité. Aucun lancement automatique ni modification de configuration.",cad));
    let mut dentaldb=column![controls::action_kind(if a.dentaldb_review_job.is_some(){"Analyse en cours…"}else{"Examiner une base DentalDB"},"folder",a.dark,ActionKind::Secondary).on_press_maybe(a.dentaldb_review_job.is_none().then_some(Message::ReviewDentalDb))].spacing(theme::SPACE);
    if let Some(s)=&a.dentaldb_review{
        dentaldb=dentaldb.push(text(format!("{} dossiers · {} cabinets · {} patients · {} lignes techniques",s.projects,s.clients,s.patients,s.tooth_work_rows)))
            .push(text(format!("Identifiants absents ou non textuels : {} · Groupes d’identifiants répétés : {}",s.missing_project_guids,s.duplicate_guid_groups)).size(theme::CAPTION))
            .push(text("Aucune commande créée. Les correspondances cliniques et techniques doivent être validées avant tout transfert.").size(theme::CAPTION))
            .push(controls::action_kind("Effacer le résultat","close",a.dark,ActionKind::Secondary).on_press(Message::ClearDentalDbReview));
    }
    if !a.dentaldb_cases.is_empty(){
        dentaldb=dentaldb.push(iced::widget::pick_list(a.dentaldb_cases.clone(),a.dentaldb_case.as_ref().map(|c|c.case_id),Message::DentalDbCase).placeholder("Choisir un dossier technique").style(theme::dropdown));
        if a.dentaldb_more{dentaldb=dentaldb.push(text("Premiers 50 dossiers uniquement.").size(theme::CAPTION));}
    }
    if let Some(case)=&a.dentaldb_case{
        dentaldb=dentaldb.push(text(format!("Dossier #{} — données source à vérifier",case.case_id)).size(theme::HEADING));
        for r in &case.rows{
            dentaldb=dentaldb.push(text(format!("Position {} · {} · {}{}{}",r.position,r.work,r.material,if r.shades.is_empty(){String::new()}else{format!(" · Teinte : {}",r.shades)},if r.reference{" · Référence non productive"}else{" · Correspondance à vérifier"})).size(theme::CAPTION));
        }
        if case.truncated{dentaldb=dentaldb.push(text("Résultat partiel : limite de lecture atteinte.").size(theme::CAPTION));}
        dentaldb=dentaldb.push(text("Numérotation, matériaux et teintes non convertis. Aucun regroupement automatique en prothèses.").size(theme::CAPTION))
            .push(controls::action_kind("Ouvrir une nouvelle commande avec référence","forward",a.dark,ActionKind::Primary).on_press_maybe((!case.truncated&&case.rows.iter().any(|r|!r.reference)&&a.dentaldb_review_job.is_none()).then_some(Message::DentalDbOpenOrder)));
    }
    if !a.dentaldb_review_error.is_empty(){dentaldb=dentaldb.push(text(&a.dentaldb_review_error).size(theme::CAPTION));}
    body=body.push(setting_card("exocad — DentalDB","Examen local en lecture seule. Aucun nom de patient affiché ni aucune modification de la base source.",dentaldb));
    let m=&a.cad_mapping;
    let mut mapping=column![controls::action_kind("Examiner un catalogue XML…","folder",a.dark,ActionKind::Secondary).on_press_maybe(available.then_some(Message::ReviewCadCatalogue))].spacing(theme::SPACE);
    if let Some(r)=&m.review{
        mapping=mapping.push(text(format!("{} · {} couples techniques déclarés",r.name,r.materials.len()))).push(text(format!("SHA-256 : {}",r.digest)).size(theme::CAPTION))
            .push(iced::widget::pick_list(r.works.clone(),m.work.clone(),Message::CadMappingWork).placeholder("Type de travail CAO").style(theme::dropdown));
        let materials=r.materials.iter().filter(|(w,_)|Some(w)==m.work.as_ref()).map(|(_,v)|v.clone()).collect::<Vec<_>>();
        mapping=mapping.push(iced::widget::pick_list(materials,m.material.clone(),Message::CadMappingMaterial).placeholder("Matériau technique").style(theme::dropdown));
        if m.material.is_some(){
            mapping=mapping.push(iced::widget::pick_list(m.choices.clone(),m.stock.clone(),Message::CadMappingStock).placeholder("Article de stock existant").style(theme::dropdown))
                .push(iced::widget::text_input("Justification de la correspondance",&m.evidence).on_input(Message::CadMappingEvidence))
                .push(controls::action_kind("Enregistrer la correspondance","save",a.dark,ActionKind::Primary).on_press_maybe((available&&m.stock.is_some()&&!m.evidence.trim().is_empty()).then_some(Message::SaveCadMapping)));
            if m.choices.is_empty(){mapping=mapping.push(text("Créez ou associez d’abord un produit structuré dans le stock.").size(theme::CAPTION));}
            for label in &m.saved{mapping=mapping.push(text(label).size(theme::CAPTION));}
        }
        mapping=mapping.push(controls::action_kind("Fermer la revue","close",a.dark,ActionKind::Quiet).on_press_maybe(available.then_some(Message::ClearCadMapping)));
    }
    if !m.error.is_empty(){mapping=mapping.push(text(&m.error).size(theme::CAPTION));}
    body=body.push(setting_card("Catalogue CAO / stock","Correspondances explicites, sans création d’article, modification des tarifs ni mouvement de stock. Une nouvelle révision du catalogue exige une nouvelle revue.",mapping));
        body
        },
        SettingsTab::Printing=>{
    body=body.push(setting_card("Impression thermique — atelier","Configurez le pilote Windows avec le rouleau choisi.",column![
            row![iced::widget::radio("58 mm",58u16,Some(a.thermal.width),Message::ThermalWidth),iced::widget::radio("80 mm",80u16,Some(a.thermal.width),Message::ThermalWidth)].spacing(theme::SPACE),
            controls::labelled("Imprimante Windows",controls::field("Nom exact de l’imprimante",&a.thermal.printer).on_input(Message::ThermalPrinter)),
            controls::action_kind("Enregistrer l’imprimante","save",a.dark,ActionKind::Secondary).on_press(Message::SaveThermal)
        ].spacing(theme::SPACE)));
        body
        },
        SettingsTab::Backup=>{
    body=body.push(setting_card("Sauvegarde quotidienne","Copie automatique de la base SQLite uniquement.",
            iced::widget::toggler(a.daily_backup).size(20).text_size(theme::BODY).spacing(theme::SPACE).label("Activée").on_toggle(Message::DailyBackup)))
        .push(setting_card("Sauvegarde complète","Base SQLite, dossiers numériques et exports. Fermez les logiciels CAD/CAM et les autres instances.",column![
            controls::action_kind("Créer une sauvegarde complète","save",a.dark,ActionKind::Primary).on_press(Message::BackupNow),
            controls::action_kind("Sauvegarder vers un autre dossier…","external",a.dark,ActionKind::Secondary).on_press(Message::BackupExternal),
            text("Utilisez un dossier local ou un support externe protégé. Les sauvegardes locales ne sont pas chiffrées ; évitez les dossiers cloud synchronisés.").size(theme::CAPTION)
        ].spacing(theme::SPACE)))
        .push(setting_card("Vérification et récupération","Prépare un dossier de récupération distinct et vérifié, sans remplacer les données actives.",column![
            controls::action_kind("Vérifier une sauvegarde complète…","check",a.dark,ActionKind::Secondary).on_press(Message::VerifyBackup),
            controls::action_kind("Préparer une récupération complète…","open",a.dark,ActionKind::Secondary).on_press(Message::RecoverComplete)
        ].spacing(theme::SPACE)))
        .push(setting_card("Cloud — expérimental","Aucun transfert automatique. Chiffrement et récupération vérifiée requis avant utilisation avec des données patient.",
            super::super::components::management_status("Non disponible · désactivé",theme::Tone::Warning)));
    let ready=!a.backup_source.trim().is_empty()&&a.backup_confirmation=="RESTAURER"&&!a.backup_password.is_empty();
    body.push(setting_card("Restaurer la base SQLite","Fermez les autres instances. Une copie de sécurité est créée avant restauration.",column![
        super::super::components::management_status("Remplace les données et les comptes",theme::Tone::Danger),
        controls::labelled("Fichier SQLite",controls::field("Chemin complet",&a.backup_source).on_input(Message::BackupSource)),
        controls::labelled("Confirmation",controls::field("Saisir RESTAURER",&a.backup_confirmation).on_input(Message::BackupConfirmation)),
        controls::labelled("Mot de passe administrateur",controls::field("Mot de passe",&a.backup_password).secure(true).on_input(Message::BackupPassword)),
        controls::action_kind("Restaurer la sauvegarde","upload",a.dark,ActionKind::Destructive).on_press_maybe(ready.then_some(Message::RestoreBackup))
    ].spacing(theme::SPACE)))
        },
        _=>{
    let mode=match a.money_mode.as_str(){"centimes"=>MoneyDisplay::Centime,"both"=>MoneyDisplay::Both,_=>MoneyDisplay::Dinar};
    body=body.push(setting_card("Affichage monétaire","Les factures et la saisie restent en DA.",column![
            iced::widget::pick_list(vec![MoneyDisplay::Dinar,MoneyDisplay::Centime,MoneyDisplay::Both],Some(mode),|v|Message::MoneyMode(v.key().into())).style(theme::dropdown),
            text(database::money(1500000,&a.money_mode)).size(theme::HEADING)
        ].spacing(theme::SPACE)));
    body=body.push(setting_card("Identité du laboratoire","Ces coordonnées figurent sur les nouvelles factures. Les anciennes restent inchangées.",column![
            controls::labelled("Raison sociale",controls::field("Nom du laboratoire",&a.issuer.name).on_input(|v|Message::IssuerField(0,v))),
            controls::labelled("Adresse",controls::field("Adresse",&a.issuer.address).on_input(|v|Message::IssuerField(1,v))),
            controls::labelled("Contact",controls::field("Téléphone / e-mail",&a.issuer.contact).on_input(|v|Message::IssuerField(2,v))),
            controls::labelled("Identifiants légaux et fiscaux",controls::field("Identifiants",&a.issuer.legal).on_input(|v|Message::IssuerField(3,v))),
            controls::action_kind("Enregistrer l’identité","save",a.dark,ActionKind::Primary).on_press(Message::SaveIssuer)
        ].spacing(theme::SPACE)));
    let mut organization=column![
        iced::widget::radio("Affectation manuelle — équipe",false,Some(a.organization.automatic),Message::OrganizationMode).size(18).text_size(theme::BODY),
        iced::widget::radio("Affectation automatique — technicien habituel",true,Some(a.organization.automatic),Message::OrganizationMode).size(18).text_size(theme::BODY)
    ].spacing(theme::SPACE);
    if a.organization.automatic{
        let choices=a.personnel.iter().filter(|p|p.active).map(|p|TechnicianChoice{id:p.id,label:format!("{} · #{}",p.name,p.id)}).collect::<Vec<_>>();
        let selected=choices.iter().find(|p|Some(p.id)==a.organization.default_person).cloned();
        if choices.is_empty(){organization=organization.push(text("Créez d’abord un technicien actif.")).push(controls::action_kind("Ouvrir Personnel","users",a.dark,ActionKind::Secondary).on_press(Message::Navigate(crate::Page::Personnel)));}
        else{organization=organization.push(iced::widget::pick_list(choices,selected,|v|Message::DefaultTechnician(v.id)).placeholder("Choisir un technicien").style(theme::dropdown));}
    }
    body=body.push(setting_card("Organisation du laboratoire","L’affectation automatique concerne uniquement les nouvelles prothèses sans choix explicite.",organization.push(controls::action_kind("Enregistrer l’organisation","save",a.dark,ActionKind::Primary).on_press_maybe((!a.organization.automatic||a.personnel.iter().any(|p|p.active&&Some(p.id)==a.organization.default_person)).then_some(Message::SaveOrganization)))));
        body
        }
    }
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum DisplayMode{Auto,Light,Dark}
impl DisplayMode{
    fn key(self)->&'static str{match self{Self::Auto=>"auto",Self::Light=>"light",Self::Dark=>"dark"}}
}
impl std::fmt::Display for DisplayMode{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(match self{Self::Auto=>"Automatique (Windows)",Self::Light=>"Clair",Self::Dark=>"Sombre"})}
}
/// Settings cards follow the shared panel tokens; vertically stacked content
/// remains usable in narrow windows rather than forcing a horizontal scrollbar.
fn setting_card<'a>(title:&'static str,description:&'static str,control:impl Into<iced::Element<'a,Message>>)->iced::Element<'a,Message>{
    container(column![text(title).size(theme::HEADING),text(description).size(theme::CAPTION),control.into()].spacing(theme::SPACE).padding(theme::PAGE_PADDING)).width(iced::Length::Fill).style(theme::panel).into()
}
pub(crate) fn appearance<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    let mode=match a.appearance_mode.as_str(){"light"=>DisplayMode::Light,"dark"=>DisplayMode::Dark,_=>DisplayMode::Auto};
    body=body.push(setting_card("Mode d’affichage","Le mode automatique suit le thème Windows au démarrage ou à la sélection.",
        iced::widget::pick_list(vec![DisplayMode::Auto,DisplayMode::Light,DisplayMode::Dark],Some(mode),|v|Message::AppearanceMode(v.key().into())).style(theme::dropdown)));
    let mut swatches=row![].spacing(theme::SPACE).align_y(iced::Alignment::Center);
    for (key,label) in theme::ACCENTS{
        let selected=a.accent==key;let color=theme::palette(a.dark,key).palette().primary;
        let hex=theme::color_hex(color);
        let mark=if selected{"<path d='M9 16l5 5 9-10' fill='none' stroke='white' stroke-width='2.4' stroke-linecap='round' stroke-linejoin='round'/>"}else{""};
        let svg=format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'><circle cx='16' cy='16' r='14' fill='{hex}'/>{mark}</svg>");
        let image=iced::widget::image(crate::raster_icons::handle(&svg,96,96)).width(30).height(30);
        let button=iced::widget::button(image).width(44).height(44).padding(5).style(move|t,s|theme::swatch(t,s,color,selected)).on_press(Message::Accent(key.into()));
        swatches=swatches.push(iced::widget::tooltip(button,text(label).size(theme::CAPTION),iced::widget::tooltip::Position::Top).style(theme::panel));
    }
    let label=theme::ACCENTS.iter().find(|(key,_)|*key==a.accent.as_str()).map(|(_,label)|*label).unwrap_or("Turquoise Novalab");
    body=body.push(setting_card("Couleur d’accentuation","Personnalise les commandes et les illustrations de l’application.",
        column![controls::horizontal(swatches),text(format!("Sélection : {label}")).size(theme::BODY)].spacing(theme::SPACE)));
    body
}

pub(crate) fn notifications<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    if a.account.as_ref().is_some_and(|u|u.role==Role::Admin){
        let mut requests=column![text("Demandes à traiter").size(theme::HEADING)];
        if a.pending_requests.is_empty(){requests=requests.push(text("Aucune demande en attente.").size(theme::BODY));}
        for r in &a.pending_requests{
            let own=a.account.as_ref().is_some_and(|u|u.id==r.account_id);
            requests=requests.push(iced::widget::rule::horizontal(1)).push(text(format!("{} · #{}",r.username,r.id)).size(theme::BODY)).push(text(&r.created).size(theme::CAPTION));
            if let Some(name)=&r.new_name{requests=requests.push(text(format!("Nom : {} → {name}",r.old_name)));}
            if let Some(function)=&r.new_function{requests=requests.push(text(format!("Fonction : {} → {function}",r.old_function)));}
            if own{requests=requests.push(text("Ancienne demande administrative : corrigez votre identité directement dans Mon compte.").size(theme::CAPTION)).push(controls::action("Mon compte","user",a.dark,false).on_press(Message::Navigate(crate::Page::MyAccount)));}
            else if a.review_request==Some(r.id){
                requests=requests.push(controls::labelled("Motif prédéfini",iced::widget::pick_list(crate::profiles::REVIEW_REASONS.to_vec(),crate::profiles::REVIEW_REASONS.iter().copied().find(|s|*s==a.review_note.as_str()),|s:&str|Message::ReviewNote(s.to_owned())).placeholder("Choisir un motif…").width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)))
                    .push(controls::labelled("Motif modifiable (obligatoire en cas de refus)",controls::field("Précisez la décision",&a.review_note).on_input(Message::ReviewNote)))
                    .push(row![controls::action_kind("Accepter","check",a.dark,ActionKind::Primary).on_press(Message::DecideIdentity(true)),
                        controls::action_kind("Refuser","close",a.dark,ActionKind::Destructive).on_press_maybe((!a.review_note.trim().is_empty()).then_some(Message::DecideIdentity(false))),
                        controls::action("Annuler","close",a.dark,false).on_press(Message::CancelReviewIdentity)].spacing(theme::SPACE));
            }else{requests=requests.push(controls::action("Examiner","open",a.dark,false).on_press(Message::ReviewIdentity(r.id)));}
        }
        body=body.push(management_panel(requests));
    }
    let mut inbox=column![row![text(format!("Notifications · {} non lues",a.unread_notices)).size(theme::HEADING).width(Length::Fill),
        controls::action("Tout marquer comme lu","check",a.dark,false).on_press_maybe((a.unread_notices>0).then_some(Message::MarkNoticeRead(None)))].spacing(theme::SPACE).align_y(iced::Alignment::Center)];
    if a.notices.is_empty(){inbox=inbox.push(text("Aucune notification.").size(theme::BODY));}
    for n in &a.notices{
        let content=column![text(&n.title).size(theme::BODY),text(&n.body).size(theme::BODY),text(format!("{} · {}",n.created,if n.read{"Lue"}else{"Non lue"})).size(theme::CAPTION)].spacing(4).width(Length::Fill);
        let mut line=row![content].spacing(theme::SPACE).align_y(iced::Alignment::Center);
        if n.stock_item_id.is_some()&&a.account.as_ref().is_some_and(|u|matches!(u.role,crate::auth::Role::Admin|crate::auth::Role::Technician)){
            line=line.push(controls::icon_action("Consulter le stock","stock",a.dark,Some(Message::OpenStockNotice(n.id))));
        }
        if let Some(id)=n.request_id{if a.pending_requests.iter().any(|r|r.id==id&&a.account.as_ref().is_some_and(|u|u.id!=r.account_id)){line=line.push(controls::icon_action("Examiner la demande","open",a.dark,Some(Message::ReviewIdentity(id))));}}
        if !n.read{line=line.push(controls::icon_action("Marquer comme lu","check",a.dark,Some(Message::MarkNoticeRead(Some(n.id)))));}
        inbox=inbox.push(iced::widget::rule::horizontal(1)).push(line);
    }
    body.push(management_panel(inbox))
}
