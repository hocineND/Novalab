use crate::{App,Message,database,migration,auth::Role};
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
                if a.update_downloaded.is_some(){body=body.push(text("SHA-256 vérifié. Sauvegarde SQLite avant installation. Fermez les autres instances. L’installateur réutilise le dossier enregistré ; en mode portable, il installe Novalab sans remplacer votre copie portable. Installateur non signé.")).push(crate::ui::controls::action("Confirmer et lancer l’installation","check",a.dark,false).on_press_maybe((!a.update_busy).then_some(Message::InstallUpdate)));}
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
                .push(text("Sauvegarde et restauration").size(22))
                .push(iced::widget::toggler(a.daily_backup).size(20).text_size(14).spacing(10).label("Sauvegarde quotidienne").on_toggle(Message::DailyBackup))
                .push(crate::ui::controls::action("Créer une sauvegarde vérifiée","save",a.dark,false).on_press(Message::BackupNow))
                .push(text("La restauration remplace les données et les comptes. Fermez les autres instances. Une copie de sécurité est créée avant restauration."))
                .push(text_input("Chemin complet du fichier SQLite",&a.backup_source).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::BackupSource))
                .push(text_input("Saisir RESTAURER",&a.backup_confirmation).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::BackupConfirmation))
                .push(text_input("Mot de passe administrateur",&a.backup_password).padding([7,10]).size(14).style(crate::ui::theme::input).secure(true).on_input(Message::BackupPassword))
                .push(crate::ui::controls::action("Restaurer la sauvegarde","upload",a.dark,false).on_press(Message::RestoreBackup))
                .push(text("Migration ProLab").size(22))
                .push(row![button("Clients").on_press(Message::ImportDataset(migration::Dataset::Clients)),button("Catalogue").on_press(Message::ImportDataset(migration::Dataset::Products)),button("Commandes").on_press(Message::ImportDataset(migration::Dataset::Orders))].spacing(8))
                .push(row![button("Factures historiques").on_press(Message::ImportDataset(migration::Dataset::Invoices)),button("Règlements historiques").on_press(Message::ImportDataset(migration::Dataset::Payments))].spacing(8))
                .push(row![button("Dépenses historiques").on_press(Message::ImportDataset(migration::Dataset::Expenses)),button("Stock historique").on_press(Message::ImportDataset(migration::Dataset::Stock))].spacing(8))
                .push(row![button("Détails prothèses").on_press(Message::ImportDataset(migration::Dataset::Prostheses)),button("Agenda").on_press(Message::ImportDataset(migration::Dataset::Agenda))].spacing(8))
                .push(text(format!("{} — CSV UTF-8 : {}",a.import_dataset.label(),a.import_dataset.header())))
                .push(text("Importer clients, catalogue puis commandes. Facturation des commandes historiques bloquée jusqu’au rapprochement."))
                .push(text_input("Chemin du CSV",&a.import_file).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::ImportFile))
                .push(text_input("Identifiant de source (ex. prolab)",&a.import_source).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::ImportSource))
                .push(crate::ui::controls::action("Simuler l’import","search",a.dark,false).on_press(Message::PreviewImport))
                .push(text_input("Saisir IMPORTER",&a.import_confirm).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::ImportConfirm))
                .push(crate::ui::controls::action("Importer les données","upload",a.dark,false).on_press(Message::ApplyImport))
                .push(text("Rapprochement des soldes historiques").size(20));
            for entry in &a.reconciliation{body=body.push(text(entry).size(13));}
    body
}


pub(crate) fn appearance<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    body=body.push(text("Mode d’affichage").size(20));
    for (mode,label) in [("light","Clair"),("dark","Sombre"),("auto","Automatique (Windows)")]{body=body.push(iced::widget::radio(label,mode,Some(a.appearance_mode.as_str()),|v|Message::AppearanceMode(v.into())).size(18).text_size(14));}
    body=body.push(text("Couleur d’accentuation").size(20));
    for (accent,label) in [("teal","Turquoise Novalab"),("blue","Bleu"),("purple","Violet"),("green","Vert"),("slate","Ardoise")]{body=body.push(iced::widget::radio(label,accent,Some(a.accent.as_str()),|v|Message::Accent(v.into())).size(18).text_size(14));}
    body.push(text("Le mode automatique suit le thème Windows au démarrage ou à la sélection.").size(13))
}
