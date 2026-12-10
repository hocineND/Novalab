//! Clinical gallery projection over existing digital asset associations.
//! No clinical inference, database writes, image IO or global cache.
use super::{import_review::Session,file_preview::{Preview,PreviewState},file_recognition::{Format,Confidence}};
use std::collections::BTreeSet;
pub const MAX_PAGE:usize=50;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum View{Unclassified,Frontal,RightLateral,LeftLateral,UpperOcclusal,LowerOcclusal,ShadeReference,Other}
impl View{
    pub const ALL:[Self;8]=[Self::Unclassified,Self::Frontal,Self::RightLateral,Self::LeftLateral,Self::UpperOcclusal,Self::LowerOcclusal,Self::ShadeReference,Self::Other];
    pub fn key(self)->&'static str{match self{Self::Unclassified=>"unclassified",Self::Frontal=>"frontal",Self::RightLateral=>"right_lateral",Self::LeftLateral=>"left_lateral",Self::UpperOcclusal=>"upper_occlusal",Self::LowerOcclusal=>"lower_occlusal",Self::ShadeReference=>"shade_reference",Self::Other=>"other"}}
    pub fn label(self)->&'static str{match self{Self::Unclassified=>"Non classée",Self::Frontal=>"Frontale",Self::RightLateral=>"Latérale droite",Self::LeftLateral=>"Latérale gauche",Self::UpperOcclusal=>"Occlusale maxillaire",Self::LowerOcclusal=>"Occlusale mandibulaire",Self::ShadeReference=>"Référence de teinte",Self::Other=>"Autre"}}
    pub fn from_key(key:&str)->Option<Self>{Self::ALL.into_iter().find(|v|v.key()==key)}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Stage{Unspecified,Before,Trial,Final}
impl Stage{
    pub fn key(self)->&'static str{match self{Self::Unspecified=>"unspecified",Self::Before=>"before",Self::Trial=>"trial",Self::Final=>"final"}}
    pub fn label(self)->&'static str{match self{Self::Unspecified=>"Non précisée",Self::Before=>"Avant",Self::Trial=>"Essayage",Self::Final=>"Finale"}}
}
#[derive(Clone,Copy,PartialEq,Eq)]
pub struct AssetKey{pub asset:i64,pub order:i64,pub prosthesis:Option<i64>,pub digest:[u8;32]}
impl AssetKey{fn valid(self)->bool{self.asset>0&&self.order>0&&self.prosthesis.map_or(true,|p|p>0)&&self.digest!=[0;32]}}
/// Only from the existing authorized, ready registry and explicit association.
/// Prefix evidence does not establish a clinical view or decodability.
pub struct LinkedPhoto{pub key:AssetKey,pub preview:Preview}
#[derive(Clone,PartialEq,Eq)]
pub struct Annotation{key:AssetKey,view:View,stage:Stage,note:String}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{Denied,Limit,WrongOrder,InvalidAsset,Duplicate,NotPhoto,Stale,InvalidNote}
impl Annotation{
    /// Review draft only; actual write must revalidate association, actor,
    /// digest and audit in existing registry transaction.
    pub fn proposed(key:AssetKey,view:View,stage:Stage,note:&str)->Result<Self,Error>{
        if !key.valid(){return Err(Error::InvalidAsset);}
        if note.len()>2048||note.chars().any(|c|c.is_control()&&!matches!(c,'\n'|'\t')){return Err(Error::InvalidNote);}
        Ok(Self{key,view,stage,note:note.to_owned()})
    }
    pub fn key(&self)->AssetKey{self.key}
    pub fn view(&self)->View{self.view}
    pub fn stage(&self)->Stage{self.stage}
    pub fn note(&self)->&str{&self.note}
    pub fn can_apply(&self)->bool{false}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum DisplayState{ThumbnailCandidate,NativeCodecPending,OriginalOnly,NeedsReview}
pub struct Card{pub key:AssetKey,pub display:DisplayState,pub annotation:Option<Annotation>}
pub struct Gallery{session:Session,order:i64,cards:Vec<Card>}
/// Adapter supplies only authorized order-scoped ready photo links, never
/// unlinked inbox assets. This check is not independent authentication.
pub trait GalleryAccess{fn allowed(&mut self,session:Session,order:i64)->bool;}
fn valid_session(s:Session)->bool{s.account>0&&s.generation!=[0;16]}
impl Gallery{
    pub fn visible(&self,session:Session,order:i64,access:&mut impl GalleryAccess)->Option<&[Card]>{
        if session==self.session&&order==self.order&&access.allowed(session,order){Some(&self.cards)}else{None}
    }
}
pub fn prepare(session:Session,order:i64,photos:Vec<LinkedPhoto>,annotations:&[Annotation],access:&mut impl GalleryAccess)->Result<Gallery,Error>{
    if order<=0||!valid_session(session)||!access.allowed(session,order){return Err(Error::Denied);}
    if photos.len()>MAX_PAGE||annotations.len()>MAX_PAGE{return Err(Error::Limit);}
    let mut seen=BTreeSet::new();let mut cards=Vec::with_capacity(photos.len());
    for p in photos{
        if !p.key.valid(){return Err(Error::InvalidAsset);}
        if p.key.order!=order{return Err(Error::WrongOrder);}
        if !seen.insert((p.key.asset,p.key.prosthesis)){return Err(Error::Duplicate);}
        let r=&p.preview.recognition;
        if !matches!(r.format,Format::Jpeg|Format::Png|Format::Heif){return Err(Error::NotPhoto);}
        let display=if !matches!(r.confidence,Confidence::ConsistentPrefix|Confidence::ContentOnly){DisplayState::NeedsReview}
        else{match p.preview.state{PreviewState::ThumbnailCandidate=>DisplayState::ThumbnailCandidate,PreviewState::NativeCodecPending=>DisplayState::NativeCodecPending,PreviewState::MetadataOnly=>DisplayState::OriginalOnly,PreviewState::NeedsReview=>DisplayState::NeedsReview}};
        let mut matching=annotations.iter().filter(|a|a.key.asset==p.key.asset&&a.key.order==order&&a.key.prosthesis==p.key.prosthesis);
        let annotation=match matching.next(){Some(a) if a.key!=p.key=>return Err(Error::Stale),Some(a)=>Some(a.clone()),None=>None};
        if matching.next().is_some(){return Err(Error::Duplicate);}
        cards.push(Card{key:p.key,display,annotation});
    }
    if annotations.iter().any(|a|!cards.iter().any(|c|c.key==a.key)){return Err(Error::Stale);}
    if !access.allowed(session,order){return Err(Error::Denied);}
    Ok(Gallery{session,order,cards})
}
#[cfg(test)]
mod tests{
    use super::*;
    struct Access(bool);
    impl GalleryAccess for Access{fn allowed(&mut self,_:Session,_:i64)->bool{self.0}}
    fn session()->Session{Session{account:1,generation:[1;16]}}
    fn photo()->LinkedPhoto{
        let x=b"\0\0\0\x18ftypheic\0\0\0\0mif1heic";
        LinkedPhoto{key:AssetKey{asset:1,order:7,prosthesis:Some(8),digest:[1;32]},preview:super::super::file_preview::inspect("heic",x,x.len() as u64).unwrap()}
    }
    #[test]fn manual_labels_and_codec_fallback(){
        let p=photo();let a=Annotation::proposed(p.key,View::ShadeReference,Stage::Trial,"").unwrap();
        let mut auth=Access(true);let g=prepare(session(),7,vec![p],&[a],&mut auth).unwrap();
        let cards=g.visible(session(),7,&mut auth).unwrap();
        assert_eq!(cards[0].display,DisplayState::NativeCodecPending);
        assert_eq!(cards[0].annotation.as_ref().unwrap().view(),View::ShadeReference);
        auth.0=false;assert!(g.visible(session(),7,&mut auth).is_none());
    }
    #[test]fn wrong_order_and_stale_annotation(){
        let mut auth=Access(true);
        assert!(matches!(prepare(session(),9,vec![photo()],&[],&mut auth),Err(Error::WrongOrder)));
        let mut k=photo().key;k.digest=[2;32];
        let a=Annotation::proposed(k,View::Frontal,Stage::Before,"").unwrap();
        assert!(matches!(prepare(session(),7,vec![photo()],&[a],&mut auth),Err(Error::Stale)));
    }
}
