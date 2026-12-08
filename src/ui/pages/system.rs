use crate::{App,Message,database,auth::Role};
use iced::{Length,widget::{Column,button,row,text,text_input}};

pub(crate) fn about<'a>(a:&'a App,mut body:Column<'a,Message>,user:&'a crate::auth::Account)->Column<'a,Message>{
            body=body.push(text("Novalab").size(34))
                .push(text(format!("Version {}",env!("CARGO_PKG_VERSION"))).size(20))
                .push(text("Windows x64 • Rust • Iced • SQLite"))
                .push(text("Prototype — données fictives uniquement"))
                .push(crate::ui::controls::action("Consulter les versions GitHub","open",a.dark,false).on_press(Message::OpenReleases));
            if user.role==Role::Admin{
                body=body.push(text("Mises à jour").size(23)).push(text(format!("Build installé : {}",crate::updates::BUILD)))
                    .push(iced::widget::toggler(a.update_dev).size(20).text_size(14).spacing(10).label("Recevoir les versions de développement").on_toggle_maybe((!a.update_busy).then_some(Message::UpdateChannel)))
                    .push(text(if a.update_dev{"Canal : développement — préférence conservée après mise à jour."}else{"Canal : stable — préférence conservée après mise à jour."}).size(13))
                    .push(crate::ui::controls::action("Rechercher les mises à jour","refresh",a.dark,false).on_press_maybe((!a.update_busy).then_some(Message::CheckUpdates)))
                    .push(text(&a.update_status));
                if let Some(v)=&a.update_available{body=body.push(text(format!("{} · {:.1} Mio",v.tag,v.size as f64/1048576.0)));if a.update_downloaded.is_none(){body=body.push(crate::ui::controls::action("Télécharger et vérifier","download",a.dark,false).on_press_maybe((!a.update_busy).then_some(Message::DownloadUpdate)));}}
                if a.update_downloaded.is_some(){body=body.push(text("SHA-256 vérifié. Sauvegarde SQLite avant installation. Fermez les autres instances. Une installation reconnue est mise à jour sans assistant puis relancée ; une copie portable conserve l’assistant normal. Installateur non signé.")).push(crate::ui::controls::action("Installer la mise à jour","check",a.dark,false).on_press_maybe((!a.update_busy).then_some(Message::InstallUpdate)));}
                body=body.push(iced::widget::horizontal_rule(1)).push(button(if a.update_advanced{"− Paramètres avancés"}else{"+ Paramètres avancés (jeton GitHub, SHA-256)"}).style(crate::ui::theme::quiet).on_press(Message::ToggleUpdateAdvanced));
                if a.update_advanced{
                    body=body.push(text("Dépôt privé : jeton GitHub limité à Novalab, Contents lecture seule.").size(13))
                    .push(text_input("Jeton GitHub", &a.update_token).padding([7,10]).size(14).style(crate::ui::theme::input).secure(true).on_input(Message::UpdateToken))
                    .push(row![crate::ui::controls::action("Enregistrer le jeton","save",a.dark,false).on_press_maybe((!a.update_busy&&!a.update_token.is_empty()).then_some(Message::StoreUpdateToken)),crate::ui::controls::action("Oublier le jeton","trash",a.dark,false).on_press_maybe((!a.update_busy).then_some(Message::ForgetUpdateToken))].spacing(8))
                    .push(text("Vérifier un installateur téléchargé").size(20))
                    .push(text("Copier le SHA-256 depuis la publication GitHub authentifiée. Une somme identique ne remplace pas une signature numérique."))
                    .push(text_input("Chemin de l’installateur",&a.update_file).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::UpdateFile))
                    .push(text_input("SHA-256 attendu",&a.update_hash).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::UpdateHash))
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
            body=body.push(text("Modifier mon mot de passe").size(20))
                .push(text_input("Mot de passe actuel",&a.old_password).padding([7,10]).size(14).style(crate::ui::theme::input).secure(true).on_input(Message::OldPassword).on_submit(Message::FocusTab(false)))
                .push(text_input("Nouveau mot de passe",&a.change_password).padding([7,10]).size(14).style(crate::ui::theme::input).secure(true).on_input(Message::ChangePassword).on_submit(Message::FocusTab(false)))
                .push(text_input("Confirmer",&a.change_confirm).padding([7,10]).size(14).style(crate::ui::theme::input).secure(true).on_input(Message::ChangeConfirm).on_submit(Message::SavePassword))
                .push(crate::ui::controls::action("Modifier","edit",a.dark,false).on_press(Message::SavePassword));
    body
}

pub(crate) fn accounts<'a>(a:&'a App,mut body:Column<'a,Message>,user:&'a crate::auth::Account)->Column<'a,Message>{
            body=body.push(text("Nouveau compte").size(20)).push(text_input("Identifiant",&a.new_name).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::NewName).on_submit(Message::FocusTab(false))).push(text_input("Mot de passe initial",&a.new_password).padding([7,10]).size(14).style(crate::ui::theme::input).secure(true).on_input(Message::NewPassword));
            for r in [Role::Admin,Role::Secretary,Role::Technician]{body=body.push(iced::widget::radio(r.label(),r,Some(a.new_role.unwrap_or(Role::Technician)),Message::NewRole).size(18).text_size(14));}
            body=body.push(crate::ui::controls::action("Créer le compte","add",a.dark,true).on_press(Message::CreateAccount));
            for u in &a.accounts{let mut line=row![text(format!("{} — {} — {}",u.username,u.role.label(),if u.active{"Actif"}else{"Inactif"})).width(Length::Fill)].spacing(8);
                if u.id!=user.id{line=line.push(button(if u.active{"Désactiver"}else{"Réactiver"}).on_press(Message::AccountActive(u.id,!u.active)));}body=body.push(line);}
    body
}

pub(crate) fn settings<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
            body=body.push(text(format!("Novalab — version {}",env!("CARGO_PKG_VERSION"))).size(20))
                .push(text("Application native Windows x64 · Rust / SQLite"))
                .push(text("Mises à jour : télécharger un installateur approuvé depuis les publications GitHub privées."))
                .push(text("Affichage monétaire").size(20));
            for (mode,label) in [("dzd","Dinars uniquement"),("centimes","Centimes uniquement"),("both","Dinars + centimes")] {
                body=body.push(iced::widget::radio(label,mode,Some(a.money_mode.as_str()),|v|Message::MoneyMode(v.into())).size(18).text_size(14));
            }
            body=body.push(text(database::money(1500000,&a.money_mode)).size(24)).push(text("Les montants des factures et la saisie restent en DA."))
                .push(text("Identité du laboratoire sur les factures").size(22))
                .push(text("Ces coordonnées sont copiées sur les nouvelles factures. Les anciennes restent inchangées."))
                .push(text_input("Raison sociale",&a.issuer.name).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(|v|Message::IssuerField(0,v)))
                .push(text_input("Adresse",&a.issuer.address).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(|v|Message::IssuerField(1,v)))
                .push(text_input("Téléphone / e-mail",&a.issuer.contact).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(|v|Message::IssuerField(2,v)))
                .push(text_input("Identifiants légaux et fiscaux",&a.issuer.legal).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(|v|Message::IssuerField(3,v)))
                .push(crate::ui::controls::action("Enregistrer l’identité","save",a.dark,true).on_press(Message::SaveIssuer))
                .push(text("Organisation du laboratoire").size(22))
                .push(iced::widget::radio("Affectation manuelle — équipe",false,Some(a.organization.automatic),Message::OrganizationMode).size(18).text_size(14))
                .push(iced::widget::radio("Affectation automatique — technicien habituel",true,Some(a.organization.automatic),Message::OrganizationMode).size(18).text_size(14));
            if a.organization.automatic{
                body=body.push(text("Les nouvelles prothèses sans choix explicite sont affectées à ce technicien. Les dossiers existants restent inchangés.").size(13));
                for person in a.personnel.iter().filter(|v|v.active){
                    body=body.push(iced::widget::radio(person.name.clone(),person.id,a.organization.default_person,Message::DefaultTechnician).size(18).text_size(14));
                }
                if !a.personnel.iter().any(|v|v.active){body=body.push(text("Créer d’abord un technicien dans Personnel.")).push(button("Ouvrir Personnel").on_press(Message::Navigate(crate::Page::Personnel)));}
            }
            body=body.push(crate::ui::controls::action("Enregistrer l’organisation","save",a.dark,true).on_press_maybe((!a.organization.automatic||a.organization.default_person.is_some()).then_some(Message::SaveOrganization)))
                .push(text("Sauvegarde et restauration").size(22))
                .push(text("La sauvegarde SQLite contient les données de gestion, pas les fichiers numériques des dossiers. Fermez les autres instances avant la restauration.").size(13))
                .push(iced::widget::toggler(a.daily_backup).size(20).text_size(14).spacing(10).label("Sauvegarde quotidienne").on_toggle(Message::DailyBackup))
                .push(crate::ui::controls::action("Créer une sauvegarde vérifiée","save",a.dark,false).on_press(Message::BackupNow))
                .push(text("La restauration remplace les données et les comptes. Fermez les autres instances. Une copie de sécurité est créée avant restauration."))
                .push(text_input("Chemin complet du fichier SQLite",&a.backup_source).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::BackupSource))
                .push(text_input("Saisir RESTAURER",&a.backup_confirmation).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::BackupConfirmation))
                .push(text_input("Mot de passe administrateur",&a.backup_password).padding([7,10]).size(14).style(crate::ui::theme::input).secure(true).on_input(Message::BackupPassword))
                .push(crate::ui::controls::action("Restaurer la sauvegarde","upload",a.dark,false).on_press(Message::RestoreBackup));
    body
}


pub(crate) fn appearance<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    body=body.push(text("Mode d’affichage").size(20));
    for (mode,label) in [("light","Clair"),("dark","Sombre"),("auto","Automatique (Windows)")]{body=body.push(iced::widget::radio(label,mode,Some(a.appearance_mode.as_str()),|v|Message::AppearanceMode(v.into())).size(18).text_size(14));}
    body=body.push(text("Couleur d’accentuation").size(20));
    for (accent,label) in [("teal","Turquoise Novalab"),("blue","Bleu"),("purple","Violet"),("green","Vert"),("slate","Ardoise")]{body=body.push(iced::widget::radio(label,accent,Some(a.accent.as_str()),|v|Message::Accent(v.into())).size(18).text_size(14));}
    body.push(text("Le mode automatique suit le thème Windows au démarrage ou à la sélection.").size(13))
}
