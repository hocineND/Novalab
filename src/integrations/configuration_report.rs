//! Small presentation model; raw XML, credentials and arguments never retained.
use super::{configuration::{self,FileState,ConfigKind},discovery::Product,effective_settings,ecosystem,change_preview,DetectedApplication};
#[derive(Debug,Clone)]
pub struct Report{
    pub application:String,
    pub files:Vec<(String,String)>,
    pub settings:Vec<(String,String)>,
    pub actions:Vec<(String,String)>,
    pub warnings:Vec<String>,
}
pub fn inspect(app:&DetectedApplication)->Report{
    let mut report=Report{application:app.candidate.product.label().into(),files:vec![],settings:vec![],actions:vec![],warnings:vec![]};
    let inventory=configuration::inspect(app);
    for f in &inventory.files{
        let name=match f.kind{ConfigKind::VendorDefaults=>"Configuration constructeur",ConfigKind::UserOverride=>"Configuration utilisateur",ConfigKind::MaterialCatalogue=>"Catalogue technique"};
        let state=match &f.state{FileState::Missing=>"Absent",FileState::Unreadable=>"Illisible",FileState::Unsafe=>"Emplacement non autorisé",FileState::TooLarge=>"Trop volumineux",FileState::Present{..}=>"Présent"};
        report.files.push((name.into(),state.into()));
    }
    let root=match app.candidate.product{Product::DentalDb=>"ApplicationSettingsDB",Product::DentalCad=>"ApplicationSettingsProviderCAD",_=>return report};
    match effective_settings::resolve_inspection(&inventory,root){
        Ok(settings)=>{
            for key in ["DataStoragePath","UserCADDataDirAsDBLocation","SQLSettings","ExoViewer3DPath","StartButtonList"]{
                if let Some(origin)=settings.origin(key){
                    let source=match origin{effective_settings::Origin::Vendor=>"Constructeur",effective_settings::Origin::Override=>"Utilisateur"};
                    report.settings.push((key.into(),source.into()));
                }
            }
        },
        Err(_)=>report.warnings.push("Structure XML ou règles de surcharge non confirmées.".into()),
    }
    if app.candidate.product==Product::DentalDb{
        let tools=ecosystem::discover(app);
        for e in tools.entries{
            let source=match e.source{ecosystem::Source::Defaults=>"Constructeur",ecosystem::Source::Override=>"Utilisateur"};
            let status=match e.status{ecosystem::Status::DefinitionOnly=>"Définition uniquement",ecosystem::Status::ExecutableFound=>"Exécutable trouvé",ecosystem::Status::WrapperOnly=>"Script ou intermédiaire",ecosystem::Status::UnresolvedPath=>"Chemin non résolu"};
            report.actions.push((e.caption,format!("{source} · {status}")));
        }
        if tools.incomplete{report.warnings.push("Liste des commandes externe partielle.".into());}
        match change_preview::prepare(app,&inventory,change_preview::Action::AddNovalabProjectHandoff){
            Ok(p)=>report.warnings.push(format!("Raccordement Novalab : {}. Écriture bloquée jusqu’à validation de la version et du contrat de lancement.",if p.intents.contains(&change_preview::Intent::CreateUserOverride){"création de surcharge proposée"}else{"adaptation de surcharge proposée"})),
            Err(_)=>report.warnings.push("Raccordement Novalab non validé pour cette installation.".into()),
        }
    }
    if inventory.blockers.iter().any(|b|*b!=configuration::Blocker::UnverifiedBuild){report.warnings.push("Emplacement ou fichiers de configuration à vérifier.".into());}
    report
}
