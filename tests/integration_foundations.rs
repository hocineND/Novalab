#![allow(dead_code, unused_imports)]
#[path = "../src/integrations/mod.rs"]
mod integrations;

/// Optional local sample; never commit proprietary catalogue files.
#[test]
#[ignore = "requires locally supplied catalogue"]
fn supplied_catalogue_acceptance(){
    use std::{fs,io::Read};
    let path=std::env::var_os("NOVALAB_CATALOGUE_FIXTURE").expect("set local fixture path");
    let file=fs::File::open(path).expect("open fixture");
    let mut bytes=Vec::new();
    file.take(8*1024*1024+1).read_to_end(&mut bytes).expect("read fixture");
    assert!(bytes.len()<=8*1024*1024,"fixture too large");
    let c=integrations::catalogue::inspect(&bytes).expect("catalogue structure");
    let r=integrations::catalogue::validation::assess(&c);
    assert_eq!(r.materials,51);
    assert_eq!(r.work_types,29);
    assert_eq!(r.material_pairs,560);
    println!("Parameter records: {}; review diagnostics: {}; omitted: {}",r.parameters,r.issues.len(),r.omitted_issues);
    // Diagnostics are evidence for manual review, not an acceptance pass.
}


// Synthetic cross-module acceptance scenarios. No patient/vendor data.
mod handoff_acceptance{
    use super::integrations::{import_request::{self,Request,Origin},import_review::{self,Session,SourceAdapter,Evidence,SourceError,ItemState},handoff_session::{Handoff,State},file_routing::{Route,Reason},clinical_gallery::{self,AssetKey,LinkedPhoto,Annotation,View,Stage,DisplayState,GalleryAccess},file_preview};
    use sha2::{Digest,Sha256};
    use std::{ffi::OsStr,time::Instant};
    const HEIF:&[u8]=b"\0\0\0\x18ftypheic\0\0\0\0mif1heic";
    const XML:&[u8]=b"<Fixture><Item/></Fixture>";
    fn session(n:u8)->Session{Session{account:1,generation:[n;16]}}
    struct Adapter{live:Session,reads:usize,enabled:bool}
    impl SourceAdapter for Adapter{
        fn authorized(&mut self,s:Session,_:Origin)->bool{self.enabled&&self.live==s}
        fn inspect(&mut self,s:Session,o:Origin,path:&OsStr,cap:usize)->Result<Evidence,SourceError>{
            if !self.authorized(s,o){return Err(SourceError::Denied);}
            self.reads+=1;
            let name=path.to_str().ok_or(SourceError::Unsafe)?;
            let bytes=if name.ends_with("case.dentalProject"){XML}
                else if name.ends_with("photo.HEIC"){HEIF}
                else if name.ends_with("wrong.pdf"){b"MZ"}
                else{return Err(SourceError::Unavailable);};
            Ok(Evidence::File{size:bytes.len() as u64,prefix:bytes[..bytes.len().min(cap)].to_vec(),digest:Some(Sha256::digest(bytes).into())})
        }
    }
    impl GalleryAccess for Adapter{
        fn allowed(&mut self,s:Session,order:i64)->bool{self.enabled&&s==self.live&&order==7}
    }
    #[test]fn vendor_intent_is_not_prescription_approval(){
        let now=Instant::now();let s=session(1);
        let mut a=Adapter{live:s,reads:0,enabled:true};
        let r=import_request::parse_external(&["--novalab-import-project-v1".into(),r"C:\Fixture\case.dentalProject".into()]).unwrap().unwrap();
        let mut handoff=Handoff::default();handoff.receive(r,now).unwrap();
        assert_eq!(handoff.state(now),State::AwaitingLogin);assert_eq!(a.reads,0);
        handoff.session_changed(Some(s));assert_eq!(a.reads,0);
        handoff.review(s,now,&mut a).unwrap();
        let review=handoff.visible(s,now,&mut a).unwrap();
        assert!(!review.can_apply());
        match &review.items()[0].state{
            ItemState::FileReview{preview,suggestion,..}=>{
                assert_eq!(preview.xml_elements,Some(2));
                assert_eq!(suggestion.route,Route::Inbox);
                assert!(suggestion.target.is_none());assert!(!suggestion.can_apply());
            },
            _=>panic!("expected advisory metadata"),
        }
        handoff.session_changed(Some(session(2)));assert_eq!(handoff.state(now),State::Empty);
    }
    #[test]fn mixed_batch_and_clinical_view_are_separate(){
        let s=session(1);let mut a=Adapter{live:s,reads:0,enabled:true};
        let r=Request::dropped(vec![r"C:\Fixture\photo.HEIC".into(),r"C:\Fixture\wrong.pdf".into(),r"C:\Fixture\missing.raw".into()]).unwrap();
        let review=import_review::prepare(&r,s,&mut a).unwrap();
        let digest=match &review.items()[0].state{
            ItemState::FileReview{suggestion,digest,..}=>{assert_eq!(suggestion.route,Route::Photos);assert!(suggestion.target.is_none());digest.unwrap()},
            _=>panic!("expected photo candidate"),
        };
        match &review.items()[1].state{
            ItemState::FileReview{suggestion,..}=>assert_eq!(suggestion.reason,Reason::FormatConflict),
            _=>panic!("expected conflict"),
        }
        assert!(matches!(&review.items()[2].state,ItemState::Unavailable(SourceError::Unavailable)));
        // Simulate a separate, authorized registry association; never derive
        // order/prosthesis from incoming filename or source metadata.
        let key=AssetKey{asset:42,order:7,prosthesis:Some(8),digest};
        let photo=LinkedPhoto{key,preview:file_preview::inspect("HEIC",HEIF,HEIF.len() as u64).unwrap()};
        let annotation=Annotation::proposed(key,View::Frontal,Stage::Before,"").unwrap();
        assert!(!annotation.can_apply());
        let gallery=clinical_gallery::prepare(s,7,vec![photo],&[annotation],&mut a).unwrap();
        let cards=gallery.visible(s,7,&mut a).unwrap();
        assert_eq!(cards[0].display,DisplayState::NativeCodecPending);
        assert!(gallery.visible(s,9,&mut a).is_none());
        a.live=session(2);assert!(gallery.visible(s,7,&mut a).is_none());
    }
}
