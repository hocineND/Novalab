//! Bounded, read-only review of explicitly selected import sources.
//! The normal managed-storage importer still validates and copies every item.
use crate::{auth,digital_storage::{ImportEntry,ImportReviewSummary}};
use crate::integrations::{import_request::{Origin,Request},import_review::{self,Session,SourceAdapter,Evidence,SourceError,ItemState}};
use std::{ffi::OsStr,io::Read,path::Path};

struct LocalSources<'a>{db:&'a Path,account:&'a auth::Account}
impl LocalSources<'_>{
    fn generation(&self)->[u8;16]{let mut value=[0u8;16];value[..8].copy_from_slice(&self.account.session_version.to_le_bytes());value[8..].copy_from_slice(&self.account.id.to_le_bytes());value}
    fn permitted(&self,session:Session,origin:Origin)->bool{
        session==Session{account:self.account.id,generation:self.generation()}
            &&auth::current(self.db,self.account.id).is_ok_and(|current|current.active&&current.role==self.account.role&&current.session_version==self.account.session_version&&super::permissions::allowed(current.role,&super::Message::ImportCaseFile))
            &&matches!(origin,Origin::Manual|Origin::Drop)
    }
    fn inspect_path(&self,path:&Path,max_prefix:usize)->Result<Evidence,SourceError>{
        use crate::integrations::discovery;
        if !path.is_absolute()||!discovery::safe_ancestors(path){return Err(SourceError::Unsafe);}
        let metadata=discovery::safe_metadata(path).ok_or(SourceError::Unsafe)?;
        let base=self.db.parent().and_then(Path::parent).ok_or(SourceError::Unavailable)?;
        let canonical_base=base.canonicalize().map_err(|_|SourceError::Unavailable)?;
        let canonical_source=path.canonicalize().map_err(|_|SourceError::Unavailable)?;
        if canonical_source.starts_with(&canonical_base)||canonical_base.starts_with(&canonical_source){return Err(SourceError::Denied);}
        if metadata.is_dir(){return Ok(Evidence::Directory);}
        if !metadata.is_file(){return Err(SourceError::Unsupported);}
        if metadata.len()>import_review::MAX_FILE_BYTES{return Err(SourceError::TooLarge);}
        let mut options=std::fs::OpenOptions::new();options.read(true);
        #[cfg(windows)]{use std::os::windows::fs::OpenOptionsExt;options.share_mode(1);}
        let mut file=options.open(path).map_err(|_|SourceError::Unavailable)?;
        let opened=file.metadata().map_err(|_|SourceError::Unavailable)?;
        if !opened.is_file()||opened.len()!=metadata.len(){return Err(SourceError::Changed);}
        let mut prefix=Vec::with_capacity(max_prefix.min(opened.len().min(usize::MAX as u64) as usize));
        file.by_ref().take(max_prefix as u64).read_to_end(&mut prefix).map_err(|_|SourceError::Unavailable)?;
        let after=file.metadata().map_err(|_|SourceError::Unavailable)?;
        if opened.len()!=after.len()||opened.modified().ok()!=after.modified().ok()||path.canonicalize().ok().as_deref()!=Some(canonical_source.as_path()){return Err(SourceError::Changed);}
        Ok(Evidence::File{size:opened.len(),prefix,digest:None})
    }
}
impl SourceAdapter for LocalSources<'_>{
    fn authorized(&mut self,session:Session,origin:Origin)->bool{self.permitted(session,origin)}
    fn inspect(&mut self,session:Session,origin:Origin,path:&OsStr,max_prefix:usize)->Result<Evidence,SourceError>{
        if !self.permitted(session,origin){return Err(SourceError::Denied);}
        self.inspect_path(Path::new(path),max_prefix)
    }
}

pub(crate) fn review(db:&Path,account:&auth::Account,entries:&[ImportEntry])->Result<Vec<ImportReviewSummary>,String>{
    let paths=entries.iter().map(|entry|entry.path.as_os_str().to_owned()).collect::<Vec<_>>();
    let request=Request::manual(paths).map_err(|_|"Sélection de fichiers à vérifier.".to_owned())?;
    let mut adapter=LocalSources{db,account};
    let reviewed=import_review::prepare(&request,Session{account:account.id,generation:adapter.generation()},&mut adapter).map_err(|_|"Vérification interrompue ; vérifiez la session et réessayez.".to_owned())?;
    reviewed.items().iter().map(|item|match &item.state{
        ItemState::DirectoryReview=>Ok(ImportReviewSummary{format:"Dossier de projet".into(),confidence:"Structure à confirmer".into(),category:crate::database::AssetCategory::Unclassified,detail:"Le contenu sera inspecté par l’importeur sécurisé. Aucun sous-dossier n’a été parcouru pendant cet examen.".into(),can_import:true}),
        ItemState::FileReview{preview,suggestion,..}=>{
            let category=crate::database::AssetCategory::from_key(suggestion.route.category_key()).unwrap_or(crate::database::AssetCategory::Unclassified);
            let format=match preview.recognition.format{
                crate::integrations::file_recognition::Format::Stl=>"STL",crate::integrations::file_recognition::Format::Obj=>"OBJ",crate::integrations::file_recognition::Format::Ply=>"PLY",crate::integrations::file_recognition::Format::Dcm=>"DCM",
                crate::integrations::file_recognition::Format::DentalProject=>"Projet DentalCAD",crate::integrations::file_recognition::Format::ConstructionInfo=>"ConstructionInfo",crate::integrations::file_recognition::Format::Xml=>"XML",
                crate::integrations::file_recognition::Format::Blend=>"Blender",crate::integrations::file_recognition::Format::Pdf=>"PDF",crate::integrations::file_recognition::Format::Png=>"PNG",crate::integrations::file_recognition::Format::Jpeg=>"JPEG",crate::integrations::file_recognition::Format::Heif=>"HEIC/HEIF",
                crate::integrations::file_recognition::Format::Zip=>"ZIP",crate::integrations::file_recognition::Format::SevenZip=>"7z",crate::integrations::file_recognition::Format::Rar=>"RAR",crate::integrations::file_recognition::Format::Raw=>"RAW",crate::integrations::file_recognition::Format::Unknown=>"Format inconnu",
            };
            let confidence=match preview.recognition.confidence{crate::integrations::file_recognition::Confidence::ConsistentPrefix=>"Signature et extension cohérentes",crate::integrations::file_recognition::Confidence::ContentOnly=>"Signature reconnue",crate::integrations::file_recognition::Confidence::ExtensionOnly=>"Extension seule",crate::integrations::file_recognition::Confidence::Conflict=>"Signature et extension contradictoires",crate::integrations::file_recognition::Confidence::BlockedExecutable=>"Exécutable refusé",crate::integrations::file_recognition::Confidence::Unknown=>"Format non reconnu"};
            let structure=preview.xml_elements.map(|count|format!(" Structure XML inspectée : {count} éléments ; champs, identité et compatibilité restent non validés.")).unwrap_or_default();
            let detail=if suggestion.route==crate::integrations::file_routing::Route::Inbox{format!("À classer : aucune association ni fonction clinique ne peut être déduite.{structure}")}else{format!("Suggestion « {} » fondée sur le format ; à confirmer. Aucun patient, dent ou matériau n’est déduit.{structure}",category_label(category))};
            let accepted= !matches!(preview.recognition.confidence,crate::integrations::file_recognition::Confidence::BlockedExecutable|crate::integrations::file_recognition::Confidence::Conflict);
            Ok(ImportReviewSummary{format:format.to_owned(),confidence:confidence.to_owned(),category,detail,can_import:accepted})
        },
        ItemState::Unavailable(error)=>{
            let detail=match error{SourceError::Denied=>"Cette source n’est pas autorisée.",SourceError::Unavailable=>"Source inaccessible.",SourceError::Unsafe=>"Chemin ou fichier non sûr.",SourceError::Changed=>"La source a changé pendant l’examen.",SourceError::Unsupported=>"Type de source non pris en charge.",SourceError::TooLarge=>"Fichier au-delà de la limite d’examen."};
            Ok(ImportReviewSummary{format:"Non examiné".into(),confidence:"À vérifier".into(),category:crate::database::AssetCategory::Unclassified,detail:detail.into(),can_import:false})
        }
    }).collect()
}
fn category_label(category:crate::database::AssetCategory)->&'static str{match category{
    crate::database::AssetCategory::Unclassified=>"à classer",crate::database::AssetCategory::Prescription=>"prescription",crate::database::AssetCategory::Scan=>"scan",crate::database::AssetCategory::Cad=>"conception CAO",crate::database::AssetCategory::Cam=>"fabrication",crate::database::AssetCategory::Photo=>"photo",crate::database::AssetCategory::Document=>"document",crate::database::AssetCategory::Archive=>"archive",crate::database::AssetCategory::Quality=>"contrôle qualité",crate::database::AssetCategory::Delivery=>"livraison",crate::database::AssetCategory::Certificate=>"certificat",crate::database::AssetCategory::Other=>"autre",
}}
