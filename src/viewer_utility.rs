//! Local inspection mode: novalab.exe --viewer [model ...].
//! No application database, dossier access, network service or model writes.
use std::{path::PathBuf,sync::Arc};
use iced::{Element,Length,Task};
use crate::viewer_media as media;
use iced::widget::{checkbox,column,container,pick_list,row,scrollable,slider,text};
use crate::mesh_viewer::{self,Mesh,Source,gpu::{Camera,DisplayMode,ModelView,Projection,ViewerEvent},
    scene::{self,Assembly,ModelStyle,Tint,MAX_MODELS},toolbar,MAX_SOURCE_BYTES,MAX_VERTICES,MAX_TRIANGLES,MAX_CURVE_SEGMENTS};

#[derive(Debug,Clone)]
struct LocalModel{path:PathBuf,name:String,mesh:Arc<Mesh>,bytes:u64,style:ModelStyle}
type SceneResult=Result<(Vec<LocalModel>,Option<Arc<Mesh>>),String>;
#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
enum DockPlacement{#[default] Bottom,Top,Left,Right}
impl DockPlacement{
    const ALL:[Self;4]=[Self::Bottom,Self::Top,Self::Left,Self::Right];
    fn horizontal(self)->bool{matches!(self,Self::Bottom|Self::Top)}
}
impl std::fmt::Display for DockPlacement{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(match self{Self::Bottom=>"En bas",Self::Top=>"En haut",Self::Left=>"À gauche",Self::Right=>"À droite"})}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum DockMenu{View,Projection,Rotation}
/// Only one native picker may be outstanding. Results identify their intent.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum Picker{Open,Add,Texture}
#[derive(Default)]
struct Utility{
    models:Vec<LocalModel>,
    media:Option<(media::Request,media::Frame)>,
    media_loading:bool,
    media_key:u64,
    media_actual:bool,
    mesh:Option<Arc<Mesh>>,
    status:String,
    camera:Camera,
    mode:DisplayMode,
    projection:Projection,
    section:mesh_viewer::section::Section,
    measurement:mesh_viewer::measurement::Measurement,
    inspection:mesh_viewer::inspection::Options,
    integrity:mesh_viewer::integrity::State,
    generation:i64,
    loading:bool,
    pending:Vec<PathBuf>,
    texture:Option<Arc<mesh_viewer::texture::Image>>,
    texture_visible:bool,
    texture_name:String,
    texture_loading:bool,
    picker:Option<Picker>,
    models_open:bool,
    settings_open:bool,
    dock_placement:DockPlacement,
    dock_menu:Option<DockMenu>,
    window_width:f32,
    window_height:f32,
    dark:bool,
    accent:String,
}
impl Utility{
    fn measurement_available(&self)->bool{
        self.models.len()==1&&self.mode!=DisplayMode::Wireframe&&self.models[0].style.uniform()[3]>=1.0
    }
    fn reset_measurement_if_needed(&mut self){
        if !self.measurement_available(){self.measurement.disable();}
    }
}
#[derive(Debug,Clone)]
enum Message{
    Open,
    Add,
    MediaLoaded(u64,media::Request,Result<media::Frame,String>),
    MediaStep(i32),
    MediaRotate(i8),
    MediaMirror,
    MediaFit(bool),
    ToggleModels,
    ToggleSettings,
    WindowResized(f32,f32),
    DismissStatus,
    DockPlacement(DockPlacement),
    DockMenu(DockMenu),
    ToggleTheme,
    OpenTexture,
    Picked(Picker,Vec<PathBuf>),
    Integrity,
    IntegrityFinished(u64,Result<mesh_viewer::integrity::Report,String>),
    TextureLoaded(i64,String,Result<Arc<mesh_viewer::texture::Image>,String>),
    ToggleTexture,
    ClearTexture,
    Load(Vec<PathBuf>),
    Loaded(i64,SceneResult),
    Remove(usize),
    Visible(usize,bool),
    Opacity(usize,u8),
    Tint(usize,Tint),
    Isolate(usize),
    ShowAll(bool),
    Input(ViewerEvent),
    Toolbar(toolbar::Event),
    Zoom(i8),
    Mode(DisplayMode),
    Projection(Projection),
    Orient(&'static str),
    Section(mesh_viewer::section::Event),
    Measure(mesh_viewer::measurement::Event),
    Inspect(mesh_viewer::inspection::Event),
    Reset,
}
fn assemble(models:Vec<LocalModel>)->SceneResult{
    let mesh=match models.len(){
        0=>None,
        1=>Some(models[0].mesh.clone()),
        _=>{
            let mut assembly=Assembly::default();
            for model in &models{assembly.push(&model.mesh)?;}
            Some(Arc::new(assembly.finish()?))
        }
    };
    Ok((models,mesh))
}
fn append(mut models:Vec<LocalModel>,paths:Vec<PathBuf>)->SceneResult{
    let mut bytes:u64=models.iter().map(|m|m.bytes).sum();
    let mut vertices:usize=models.iter().map(|m|m.mesh.positions().len()).sum();
    let mut triangles:usize=models.iter().map(|m|m.mesh.triangles().len()).sum();
    let mut curves:usize=models.iter().map(|m|m.mesh.curves().len()).sum();
    for path in paths{
        let path=std::fs::canonicalize(&path).map_err(|_|format!("Impossible d’ouvrir : {}",path.display()))?;
        if models.iter().any(|m|m.path==path){continue;}
        if models.len()>=MAX_MODELS{return Err(format!("Limite de {MAX_MODELS} modèles par scène."));}
        let name=path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        let source=Source::read_local(&path,MAX_SOURCE_BYTES.saturating_sub(bytes)).map_err(|e|format!("{name} : {e}"))?;
        let source_bytes=source.bytes().len() as u64;
        let mesh=Arc::new(mesh_viewer::parse(&source).map_err(|e|format!("{name} : {e}"))?);
        drop(source);
        vertices=vertices.saturating_add(mesh.positions().len());
        triangles=triangles.saturating_add(mesh.triangles().len());
        curves=curves.saturating_add(mesh.curves().len());
        if vertices>MAX_VERTICES||triangles>MAX_TRIANGLES||curves>MAX_CURVE_SEGMENTS{return Err("Scène trop volumineuse : limite globale de sommets ou de faces.".into());}
        bytes=bytes.saturating_add(source_bytes);
        models.push(LocalModel{path,name,mesh,bytes:source_bytes,style:ModelStyle::default()});
    }
    assemble(models)
}
fn job(state:&mut Utility,work:impl FnOnce(Vec<LocalModel>)->SceneResult+Send+'static)->Task<Message>{
    state.generation=state.generation.wrapping_add(1);
    let id=state.generation;
    let models=state.models.clone();
    state.loading=true;
    state.texture_loading=false;
    state.status="Chargement de la scène…".into();
    let (tx,rx)=futures_channel::oneshot::channel();
    if std::thread::Builder::new().name("novaviewer-scene".into()).spawn(move||{
        let _=tx.send(work(models));
    }).is_err(){
        state.loading=false;state.status="Chargement indisponible.".into();
        return Task::none();
    }
    Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Chargement interrompu.".into()))},
        move|result|Message::Loaded(id,result))
}
fn media_job(state:&mut Utility,request:media::Request)->Task<Message>{
    if state.loading||state.media_loading||state.texture_loading||state.picker.is_some(){return Task::none();}
    state.media_key=state.media_key.wrapping_add(1);
    let id=state.media_key;
    state.media_loading=true;
    state.status="Chargement de l’aperçu…".into();
    let captured=request.clone();
    let (tx,rx)=futures_channel::oneshot::channel();
    if std::thread::Builder::new().name("novaviewer-media".into()).spawn(move||{
        let _=tx.send(media::render(&captured));
    }).is_err(){state.media_loading=false;state.status="Chargement indisponible.".into();return Task::none();}
    Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Chargement interrompu.".into()))},
        move|result|Message::MediaLoaded(id,request.clone(),result))
}
fn load(state:&mut Utility,paths:Vec<PathBuf>)->Task<Message>{
    if paths.is_empty(){return Task::none();}
    if state.media_loading{state.status="Attendez la fin du chargement.".into();return Task::none();}
    if paths.iter().any(|p|media::kind(p).is_some()){
        if state.loading||!state.models.is_empty(){
            state.status="Utilisez Ouvrir pour afficher des photos ou un PDF dans une fenêtre indépendante.".into();return Task::none();
        }
        return match media::Request::new(paths){
            Ok(request)=>media_job(state,request),
            Err(error)=>{state.status=error;Task::none()},
        };
    }
    if state.media.is_some(){
        state.status="Utilisez Ouvrir pour afficher des modèles dans une fenêtre indépendante.".into();return Task::none();
    }
    if state.loading{
        for path in paths.into_iter().take(MAX_MODELS+1){
            if state.pending.len()>=MAX_MODELS+1{break;}
            if !state.pending.contains(&path){state.pending.push(path);}
        }
        return Task::none();
    }
    if paths.len()>MAX_MODELS{
        state.status=format!("Sélectionnez au maximum {MAX_MODELS} fichiers.");
        return Task::none();
    }
    job(state,move|models|append(models,paths))
}
fn pick(state:&mut Utility,kind:Picker)->Task<Message>{
    if state.picker.is_some()||state.loading||state.media_loading||state.texture_loading{return Task::none();}
    state.picker=Some(kind);
    // rfd's Windows async backend opens the native COM dialog on its own
    // thread. Never block the Iced/winit update thread with pick_files().
    Task::perform(async move{
        let dialog=rfd::AsyncFileDialog::new();
        if kind==Picker::Texture{
            dialog.set_title("Choisir la texture UV du modèle")
                .add_filter("Image PNG ou JPEG",&["png","jpg","jpeg"])
                .pick_file().await.map(|f|vec![f.path().to_path_buf()]).unwrap_or_default()
        }else{
            let dialog=dialog.set_title(if kind==Picker::Open{"Ouvrir des fichiers"}else{"Ajouter à la scène actuelle"});
            let dialog=if kind==Picker::Open{
                dialog.add_filter("Fichiers pris en charge",&["stl","ply","obj","dcm","png","jpg","jpeg","pdf"])
                    .add_filter("Photos",&["png","jpg","jpeg"]).add_filter("Documents PDF",&["pdf"])
            }else{dialog};
            dialog.add_filter("Modèles 3D",&["stl","ply","obj","dcm"])
                .pick_files().await.map(|files|files.into_iter().map(|f|f.path().to_path_buf()).collect()).unwrap_or_default()
        }
    },move|paths|Message::Picked(kind,paths))
}
fn update(state:&mut Utility,message:Message)->Task<Message>{
    // Keep the scene stable while a dialog is outstanding. Camera actions
    // and ordinary view settings remain responsive; closing the window is
    // still handled by Iced, not by a modal update call.
    if state.picker.is_some()&&matches!(&message,Message::Load(_)|Message::Remove(_)){
        state.status="Terminez d’abord la sélection de fichiers.".into();
        return Task::none();
    }
    if let Message::WindowResized(width,height)=&message{state.window_width=*width;state.window_height=*height;return Task::none();}
    if state.loading&&!matches!(&message,Message::Load(_)|Message::Loaded(..)|Message::IntegrityFinished(..)){return Task::none();}
    if state.media_loading&&!matches!(&message,Message::MediaLoaded(..)|Message::ToggleTheme|Message::ToggleSettings|Message::DockPlacement(_)|Message::DismissStatus){return Task::none();}
    match message{
        Message::MediaLoaded(id,mut request,result) if state.media_loading&&id==state.media_key=>{
            state.media_loading=false;
            match result{
                Ok(frame)=>{
                    request.page=frame.page;
                    state.media=Some((request,frame));state.media_actual=false;
                    state.models_open=false;state.dock_menu=None;state.integrity.open=false;
                    state.status.clear();
                },
                Err(error)=>state.status=error,
            }
        },
        Message::MediaLoaded(..)=>{},
        Message::MediaStep(delta)=>{
            if let Some(request)=state.media.as_ref().and_then(|(r,f)|r.moved(delta,f.pages)){return media_job(state,request);}
        },
        Message::MediaRotate(delta)=>{
            if let Some(mut request)=state.media.as_ref().filter(|(r,_)|r.kind==media::Kind::Photo).map(|(r,_)|r.clone()){
                request.turns=(i16::from(request.turns)+i16::from(delta)).rem_euclid(4) as u8;
                return media_job(state,request);
            }
        },
        Message::MediaMirror=>{
            if let Some(mut request)=state.media.as_ref().filter(|(r,_)|r.kind==media::Kind::Photo).map(|(r,_)|r.clone()){
                request.mirror=!request.mirror;return media_job(state,request);
            }
        },
        Message::MediaFit(actual)=>{if state.media.is_some(){state.media_actual=actual;state.media_key=state.media_key.wrapping_add(1);}},
        Message::Integrity=>{
            state.dock_menu=None;state.models_open=false;state.settings_open=false;
            if let Some(mesh)=state.mesh.clone(){
                if let Some((token,rx))=state.integrity.toggle(mesh){
                    return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Analyse interrompue.".into()))},move|result|Message::IntegrityFinished(token,result));
                }
            }
        },
        Message::IntegrityFinished(token,result)=>state.integrity.finish(token,result),
        Message::OpenTexture=>{
            if state.models.len()==1&&state.mesh.as_ref().is_some_and(|m|m.uv().is_some()){
                return pick(state,Picker::Texture);
            }
        },
        Message::Picked(kind,mut paths) if state.picker==Some(kind)=>{
            state.picker=None;
            if paths.is_empty(){return Task::none();}
            if kind==Picker::Texture{
                if state.models.len()!=1||!state.mesh.as_ref().is_some_and(|m|m.uv().is_some()){return Task::none();}
                let path=paths.remove(0);
                let id=state.generation;let name=path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
                let (tx,rx)=futures_channel::oneshot::channel();
                state.texture_loading=true;
                if std::thread::Builder::new().name("novaviewer-texture".into()).spawn(move||{
                    let _=tx.send(mesh_viewer::texture::Image::read(&path).map(Arc::new));
                }).is_err(){state.texture_loading=false;state.status="Chargement de texture indisponible.".into();return Task::none();}
                return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Chargement de texture interrompu.".into()))},move|result|Message::TextureLoaded(id,name.clone(),result));
            }
            let contains_media=paths.iter().any(|p|media::kind(p).is_some());
            if contains_media{
                if kind!=Picker::Open{state.status="Ajoutez uniquement des modèles 3D à la scène.".into();return Task::none();}
                if let Err(error)=media::Request::new(paths.clone()){state.status=error;return Task::none();}
            }else if paths.len()>MAX_MODELS{state.status=format!("Sélectionnez au maximum {MAX_MODELS} fichiers.");return Task::none();}
            if kind==Picker::Open&&(!state.models.is_empty()||state.media.is_some()){
                match std::env::current_exe().and_then(|exe|std::process::Command::new(exe).arg("--viewer").args(&paths).spawn()){
                    Ok(_)=>state.status.clear(),
                    Err(error)=>state.status=format!("Impossible d’ouvrir une nouvelle fenêtre : {error}")
                }
                return Task::none();
            }
            return load(state,paths);
        },
        Message::Picked(..)=>{},
        Message::TextureLoaded(id,name,result) if id==state.generation&&state.texture_loading=>{
            state.texture_loading=false;
            match result{
                Ok(image)=>{state.texture=Some(image);state.texture_name=name;state.texture_visible=true;state.mode=DisplayMode::Solid;
                    if let Some(model)=state.models.first_mut(){model.style.tint=Tint::Original;}
                    state.status.clear();},
                Err(error)=>state.status=error,
            }
        },
        Message::TextureLoaded(..)=>{},
        Message::ToggleTexture=>{if state.texture.is_some(){state.texture_visible=!state.texture_visible;if state.texture_visible&&state.mode==DisplayMode::Wireframe{state.mode=DisplayMode::Solid;}}},
        Message::ClearTexture=>{state.texture=None;state.texture_name.clear();state.texture_visible=false;state.texture_loading=false;},
        Message::ToggleModels=>{state.models_open=!state.models_open;state.settings_open=false;state.dock_menu=None;state.integrity.open=false;},
        Message::ToggleSettings=>{state.settings_open=!state.settings_open;state.models_open=false;state.dock_menu=None;state.integrity.open=false;},
        Message::WindowResized(..)=>{},
        Message::DismissStatus=>state.status.clear(),
        Message::DockPlacement(placement)=>{state.dock_placement=placement;state.dock_menu=None;},
        Message::DockMenu(menu)=>{state.dock_menu=if state.dock_menu==Some(menu){None}else{Some(menu)};state.models_open=false;state.settings_open=false;state.integrity.open=false;},
        Message::ToggleTheme=>state.dark=!state.dark,
        Message::Open=>return pick(state,Picker::Open),
        Message::Add=>{if state.media.is_none(){return pick(state,Picker::Add);}},
        Message::Load(paths)=>return load(state,paths),
        Message::Loaded(id,result) if id==state.generation=>{
            state.loading=false;
            match result{
                Ok((models,mesh))=>{
                    state.models=models;state.mesh=mesh;state.camera=Camera::default();state.integrity=Default::default();
                    if state.models.is_empty(){state.models_open=false;state.dock_menu=None;}
                    state.texture=None;state.texture_name.clear();state.texture_visible=false;state.texture_loading=false;state.inspection.textures=true;
                    state.section=Default::default();state.measurement=Default::default();
                    state.mode=if state.mesh.as_ref().is_some_and(|m|m.colors().is_some()){DisplayMode::ScanColors}else{DisplayMode::Solid};
                    state.status.clear();
                },
                Err(error)=>state.status=error,
            }
            if !state.pending.is_empty(){
                let paths=std::mem::take(&mut state.pending);
                return load(state,paths);
            }
        },
        Message::Loaded(..)=>{},
        Message::Remove(index)=>{
            if index<state.models.len(){return job(state,move|mut models|{models.remove(index);assemble(models)});}
        },
        Message::Visible(index,value)=>{
            if let Some(model)=state.models.get_mut(index){model.style.visible=value;}
            state.reset_measurement_if_needed();
        },
        Message::Opacity(index,value)=>{
            if let Some(model)=state.models.get_mut(index){model.style.opacity=value.min(100);}
            state.reset_measurement_if_needed();
        },
        Message::Tint(index,tint)=>{if let Some(model)=state.models.get_mut(index){model.style.tint=tint;}},
        Message::Isolate(index)=>{
            let mut styles:Vec<_>=state.models.iter().map(|m|m.style).collect();
            scene::isolate(&mut styles,index);
            for (model,style) in state.models.iter_mut().zip(styles){model.style=style;}
            state.reset_measurement_if_needed();
        },
        Message::ShowAll(visible)=>{
            for model in &mut state.models{model.style.visible=visible;}
        },
        Message::Input(event)=>{
            if state.mesh.is_some(){
                match event{
                    ViewerEvent::Drag(None,id,dx,dy,pan) if id==state.generation=>state.camera.drag(dx,dy,pan),
                    ViewerEvent::Gesture(None,id,dx,dy,ratio,pan) if id==state.generation=>state.camera.gesture(dx,dy,ratio,pan),
                    ViewerEvent::Wheel(None,id,steps) if id==state.generation=>state.camera.wheel(steps),
                    ViewerEvent::Pick(None,id,hit) if id==state.generation&&state.measurement_available()=>state.measurement.pick(hit),
                    ViewerEvent::Reset=>state.camera=Camera::default(),
                    _=>{},
                }
            }
        },
        Message::Toolbar(event)=>return update(state,match event{
            toolbar::Event::Fit=>Message::Reset,
            toolbar::Event::Integrity=>Message::Integrity,
            toolbar::Event::Zoom(v)=>Message::Zoom(v),
            toolbar::Event::Orient(v)=>Message::Orient(v),
            toolbar::Event::Mode(v)=>Message::Mode(v),
            toolbar::Event::Projection(v)=>Message::Projection(v),
            toolbar::Event::Inspect(v)=>Message::Inspect(v),
            toolbar::Event::Section(v)=>Message::Section(v),
            toolbar::Event::Measure(v)=>Message::Measure(v),
        }),
        Message::Zoom(v)=>state.camera.zoom=(state.camera.zoom*1.2f32.powi(v as i32)).clamp(0.25,8.0),
        Message::Mode(mode)=>{
            if mode!=DisplayMode::ScanColors||state.mesh.as_ref().is_some_and(|m|m.colors().is_some()){
                state.mode=mode;state.reset_measurement_if_needed();
            }
        },
        Message::Projection(projection)=>{state.projection=projection;state.dock_menu=None;},
        Message::Section(event)=>{state.section.update(event);if !matches!(event,mesh_viewer::section::Event::Contour){state.measurement.clear();}},
        Message::Measure(event)=>{if state.measurement_available()||(state.models.len()==1&&matches!(event,mesh_viewer::measurement::Event::Millimetres(_))){state.measurement.update(event);}},
        Message::Inspect(event)=>{if let mesh_viewer::inspection::Event::Backfaces(_)=event{state.measurement.clear();}if matches!(event,mesh_viewer::inspection::Event::Rotation(_)){state.dock_menu=None;}state.inspection.update(event);},
        Message::Orient(name)=>{state.camera.orient(name);state.dock_menu=None;},
        Message::Reset=>state.camera=Camera::default(),
    }
    Task::none()
}
fn models_panel(state:&Utility)->Element<'_,Message>{
    let show=state.models.iter().any(|model|!model.style.visible);
    let mut list=column![row![text(format!("Modèles ({}/{})",state.models.len(),MAX_MODELS)).width(Length::Fill),
        toolbar::icon("eye",if show{"Tout afficher"}else{"Tout masquer"},state.dark,!show,Some(Message::ShowAll(show))),toolbar::icon("close","Masquer les modèles",state.dark,false,Some(Message::ToggleModels))].align_y(iced::Alignment::Center)].spacing(8);
    for (i,model) in state.models.iter().enumerate(){
        let style=model.style;
        list=list.push(iced::widget::rule::horizontal(1))
            .push(checkbox(style.visible).label(model.name.clone()).on_toggle(move|v|Message::Visible(i,v)).width(Length::Fill))
            .push(row![pick_list(Tint::ALL.to_vec(),Some(style.tint),move|v|Message::Tint(i,v)).width(Length::Fill),
                toolbar::icon("mesh_isolate","Isoler ce modèle",state.dark,false,Some(Message::Isolate(i))),toolbar::icon("close","Retirer de la scène",state.dark,false,Some(Message::Remove(i)))].spacing(4))
            .push(row![slider(0..=100,style.opacity,move|v|Message::Opacity(i,v)).step(5u8).width(Length::Fill),
                text(format!("{} %",style.opacity)).size(12)].spacing(6).align_y(iced::Alignment::Center));
    }
    if state.models.len()>1{
        list=list.push(text("Repère commun supposé · alignement non vérifié · transparence indicative").size(12));
    }
    container(scrollable(list).height(Length::Shrink)).width(238).max_height((state.window_height-170.).max(100.)).padding(8).style(floating_style).into()
}
// Floating cards are opaque only within their actual content bounds.
fn floating_style(theme:&iced::Theme)->container::Style{
    let mut style=crate::ui::theme::floating_panel(theme);
    style.border.radius=12.0.into();
    style
}
fn floating<'a>(content:Element<'a,Message>,x:iced::alignment::Horizontal,y:iced::alignment::Vertical,padding:iced::Padding)->Element<'a,Message>{
    container(iced::widget::opaque(content)).width(Length::Fill).height(Length::Fill).align_x(x).align_y(y).padding(padding).into()
}
fn dock_labels(width:f32,_models_open:bool,extra_tools:usize)->[bool;4]{
    let mut remaining=width-24.0-(19+extra_tools) as f32*38.0-12.0;
    let mut labels=[false;4];
    for (index,cost) in [(0,68.0),(1,108.0),(2,115.0),(3,74.0)]{
        if remaining>=cost{labels[index]=true;remaining-=cost;}
    }
    labels
}
fn view(state:&Utility)->Element<'_,Message>{
    use iced::alignment::{Horizontal as H,Vertical as V};
    let dark=state.dark;
    let can_pick=!state.loading&&!state.media_loading&&!state.texture_loading&&state.picker.is_none();
    let horizontal=state.dock_placement.horizontal();
    let mesh=state.mesh.as_ref().filter(|_|!state.loading);
    let mut items=vec![
        toolbar::icon("folder","Ouvrir des fichiers",dark,false,can_pick.then_some(Message::Open)),
    ];
    if state.media.is_none()&&!state.media_loading{
        items.push(toolbar::icon("mesh_add_model","Ajouter un modèle à cette scène",dark,false,(can_pick&&state.models.len()<MAX_MODELS).then_some(Message::Add)));
    }
    let mut options=column![].spacing(6);
    let mut has_options=false;
    let mut details=column![].spacing(6);
    let mut orientation="Libre";
    let mut labels=[false;4];
    let surface:Element<'_,Message>=if let Some((request,frame))=&state.media{
        let enabled=can_pick;
        let previous=request.moved(-1,frame.pages).is_some();
        let next=request.moved(1,frame.pages).is_some();
        items.extend([
            toolbar::icon("back","Précédent",dark,false,(enabled&&previous).then_some(Message::MediaStep(-1))),
            toolbar::icon("forward","Suivant",dark,false,(enabled&&next).then_some(Message::MediaStep(1))),
            toolbar::icon("fit_page","Ajuster à la fenêtre",dark,!state.media_actual,enabled.then_some(Message::MediaFit(false))),
            toolbar::icon("expand","Pixels de rendu sans ajustement",dark,state.media_actual,enabled.then_some(Message::MediaFit(true))),
        ]);
        if request.kind==media::Kind::Photo{
            items.extend([
                toolbar::icon("photo_rotate_left","Pivoter à gauche",dark,false,enabled.then_some(Message::MediaRotate(-1))),
                toolbar::icon("photo_rotate_right","Pivoter à droite",dark,false,enabled.then_some(Message::MediaRotate(1))),
                toolbar::icon("photo_mirror","Miroir horizontal",dark,request.mirror,enabled.then_some(Message::MediaMirror)),
            ]);
        }
        let name=request.path().file_name().unwrap_or(request.path().as_os_str()).to_string_lossy().into_owned();
        let index=if request.kind==media::Kind::Photo{format!("Photo {} / {}",request.index+1,request.paths.len())}else{format!("Page {} / {}",frame.page+1,frame.pages)};
        details=details.push(text(name.clone()).size(12)).push(text(frame.detail.clone()).size(12));
        let image:Element<'_,Message>=iced::widget::image::viewer(frame.bitmap.clone())
            .width(Length::Fill).height(Length::Fill)
            .content_fit(if state.media_actual{iced::ContentFit::None}else{iced::ContentFit::Contain})
            .min_scale(0.25).max_scale(8.0).into();
        let resettable=iced::widget::keyed_column([(state.media_key,image)]).width(Length::Fill).height(Length::Fill);
        // Keep the content canvas full-size; the only persistent document
        // context is a compact name/page line inside the canvas.
        column![container(text(format!("{name} · {index}")).size(12)).padding(8),
            resettable].height(Length::Fill).width(Length::Fill).into()
    }else if let Some(mesh)=mesh{
        let tools=toolbar::State{
            camera:state.camera,mode:state.mode,projection:state.projection,inspection:state.inspection,
            section:state.section,measurement:state.measurement,can_measure:state.measurement_available(),
            has_colors:mesh.colors().is_some(),has_curves:!mesh.curves().is_empty(),has_texture:mesh.embedded_texture().is_some(),integrity_open:state.integrity.open,dark,
        };
        if horizontal{labels=dock_labels(state.window_width,state.models_open,usize::from(tools.has_curves)+usize::from(tools.has_texture));}
        orientation=mesh_viewer::gpu::current_orientation(state.camera.yaw,state.camera.pitch);
        items.extend([
            toolbar::setting("mesh_models","Afficher / masquer les modèles",&format!("Modèles ({})",state.models.len()),dark,state.models_open,labels[3],Message::ToggleModels),
            toolbar::setting("mesh_view","Choisir une vue",if orientation=="Libre"{"Vue libre"}else{orientation},dark,state.dock_menu==Some(DockMenu::View),labels[0],Message::DockMenu(DockMenu::View)),
            toolbar::setting("mesh_projection","Choisir la projection",&state.projection.to_string(),dark,state.dock_menu==Some(DockMenu::Projection),labels[1],Message::DockMenu(DockMenu::Projection)),
            toolbar::setting("mesh_rotation","Choisir la rotation",&state.inspection.rotation.to_string(),dark,state.dock_menu==Some(DockMenu::Rotation),labels[2],Message::DockMenu(DockMenu::Rotation)),
        ]);
        items.extend(toolbar::dock_items(tools).into_iter().map(|item|item.map(Message::Toolbar)));
        if state.inspection.axes||state.section.active()||state.measurement.enabled{
            options=options.push(toolbar::context(tools).map(Message::Toolbar));has_options=true;
        }
        if state.inspection.bounds{options=options.push(toolbar::dimensions(mesh,state.measurement).map(Message::Toolbar));has_options=true;}
        if state.section.contour_active(){
            let styles:Vec<_>=state.models.iter().map(|m|m.style).collect();
            options=options.push(mesh_viewer::contour::view(mesh.clone(),state.section,&styles).map(Message::Section));has_options=true;
        }
        details=details.push(text(format!("{} modèle(s) · {} sommets · {} faces",state.models.len(),mesh.positions().len(),mesh.triangles().len())).size(12));
        if mesh.control_polygon{details=details.push(text("DCM : points de contrôle reliés, courbe exacte non garantie.").size(12));}
        if mesh.texture_warning{details=details.push(text("Certaines textures DCM ne sont pas affichées.").size(12));}
        if mesh.curve_warning{details=details.push(text("Certaines courbes ou surfaces libres ne sont pas prises en charge.").size(12));}
        if state.models.len()==1&&mesh.uv().is_some(){
            let mut bar=row![toolbar::icon("mesh_texture","Choisir une image de texture UV",dark,false,can_pick.then_some(Message::OpenTexture)),
                text(if state.texture_loading{"Chargement de la texture…"}else if state.texture_name.is_empty(){"Texture UV : PNG / JPEG"}else{state.texture_name.as_str()}).size(12).width(Length::Fill)].spacing(4).align_y(iced::Alignment::Center);
            if state.texture.is_some(){bar=bar.push(toolbar::icon(if state.texture_visible{"eye"}else{"eye_off"},"Afficher / masquer la texture",dark,state.texture_visible,Some(Message::ToggleTexture)))
                .push(toolbar::icon("close","Retirer la texture",dark,false,Some(Message::ClearTexture)));}
            details=details.push(bar);
        }
        let surface:Element<'_,ViewerEvent>=iced::widget::shader(ModelView{
            mesh:mesh.clone(),camera:state.camera,owner:None,asset:state.generation,expanded:false,
            mode:state.mode,styles:state.models.iter().map(|m|m.style).collect(),projection:state.projection,
            section:state.section,measurement:state.measurement,inspection:state.inspection,
            texture:if state.texture.is_some(){if state.texture_visible{state.texture.clone()}else{None}}else if state.inspection.textures{mesh.embedded_texture()}else{None},
        }).width(Length::Fill).height(Length::Fill).into();
        surface.map(Message::Input)
    }else{
        container(text(if state.media_loading{"Chargement de l’aperçu…"}else if state.loading{"Chargement de la scène…"}else{"Ouvrez ou déposez un modèle 3D, une photo PNG/JPEG ou un PDF."}).size(15))
            .center_x(Length::Fill).center_y(Length::Fill).into()
    };
    items.push(toolbar::icon("settings","Options d’affichage",dark,state.settings_open,Some(Message::ToggleSettings)));
    let count=items.len();
    let dock:Element<'_,Message>=if horizontal{
        let width=(count as f32*38.0+10.0+labels.iter().zip([68.,108.,115.,74.]).map(|(on,w)|if *on{w}else{0.}).sum::<f32>()).min((state.window_width-24.).max(60.));
        container(crate::ui::horizontal(row(items).spacing(2).align_y(iced::Alignment::Center))).width(width).padding(4).style(floating_style).into()
    }else{
        let height=(count as f32*38.0+8.0).min((state.window_height-24.).max(48.));
        container(scrollable(column(items).spacing(2)).height(Length::Fill)).width(48).height(height).padding(4).style(floating_style).into()
    };
    let base=toolbar::viewport(surface,None,Length::Fill,dark);
    let mut stack=iced::widget::Stack::new().push(base).width(Length::Fill).height(Length::Fill);
    let (dx,dy)=match state.dock_placement{DockPlacement::Top=>(H::Center,V::Top),DockPlacement::Bottom=>(H::Center,V::Bottom),DockPlacement::Left=>(H::Left,V::Center),DockPlacement::Right=>(H::Right,V::Center)};
    let (px,py,pp)=match state.dock_placement{
        DockPlacement::Top=>(H::Center,V::Top,iced::Padding{top:68.,right:12.,bottom:12.,left:12.}),
        DockPlacement::Bottom=>(H::Center,V::Bottom,iced::Padding{top:12.,right:12.,bottom:68.,left:12.}),
        DockPlacement::Left=>(H::Left,V::Center,iced::Padding{top:12.,right:12.,bottom:12.,left:72.}),
        DockPlacement::Right=>(H::Right,V::Center,iced::Padding{top:12.,right:72.,bottom:12.,left:12.}),
    };
    let corner=if state.dock_placement==DockPlacement::Right{H::Left}else{H::Right};
    if mesh.is_some()&&state.inspection.cube{
        stack=stack.push(floating(toolbar::cube(state.camera).map(Message::Toolbar),corner,V::Top,iced::Padding{top:if state.dock_placement==DockPlacement::Top{68.}else{12.},right:12.,bottom:12.,left:12.}));
    }
    let mut popup:Option<Element<'_,Message>>=None;
    if state.models_open&&mesh.is_some(){
        let top=12.+if state.dock_placement==DockPlacement::Top{56.}else{0.}+if state.inspection.cube{88.}else{0.};
        stack=stack.push(floating(models_panel(state),corner,V::Top,iced::Padding{top,right:12.,bottom:68.,left:12.}));
    }else if state.settings_open{
        popup=Some(column![
            row![text("Paramètres").size(14).width(Length::Fill),toolbar::icon("close","Fermer les paramètres",dark,false,Some(Message::ToggleSettings))].align_y(iced::Alignment::Center),
            row![text("Position du dock").size(12).width(Length::Fill),iced::widget::image(crate::nav_icons::handle(match state.dock_placement{DockPlacement::Top=>"dock_top",DockPlacement::Bottom=>"dock_bottom",DockPlacement::Left=>"dock_left",DockPlacement::Right=>"dock_right"},if dark{"#e6e6e6"}else{"#323232"})).width(20).height(20),pick_list(DockPlacement::ALL.to_vec(),Some(state.dock_placement),Message::DockPlacement)].spacing(6).align_y(iced::Alignment::Center),
            toolbar::setting(if dark{"sun"}else{"moon"},"Changer le thème",if dark{"Thème clair"}else{"Thème sombre"},dark,false,true,Message::ToggleTheme),
            text(if state.media.is_some(){"Molette : zoom · glisser : déplacer"}else{"Clic droit : rotation · gauche / milieu : déplacement · molette : zoom"}).size(12),
            details
        ].spacing(8).into());
    }else if state.integrity.open&&mesh.is_some(){
        popup=Some(column![
            row![text("Analyse du maillage").size(14).width(Length::Fill),toolbar::icon("close","Fermer le rapport",dark,false,Some(Message::Integrity))].align_y(iced::Alignment::Center),
            text("Détecte les défauts de géométrie. Ne répare pas le scan.").size(12),
            mesh_viewer::integrity::panel(&state.integrity)
        ].spacing(6).into());
    }else if let Some(menu)=state.dock_menu{
        let mut choices=column![].spacing(2);
        match menu{
            DockMenu::View=>{choices=choices.push(text("Vue").size(13));for name in mesh_viewer::gpu::VIEWS{choices=choices.push(toolbar::setting("mesh_view",name,name,dark,orientation==name,true,Message::Orient(name)));}},
            DockMenu::Projection=>{choices=choices.push(text("Projection").size(13));for p in [Projection::Orthographic,Projection::Perspective]{choices=choices.push(toolbar::setting("mesh_projection","Choisir la projection",&p.to_string(),dark,state.projection==p,true,Message::Projection(p)));}},
            DockMenu::Rotation=>{choices=choices.push(text("Rotation").size(13));for r in mesh_viewer::inspection::Rotation::ALL{choices=choices.push(toolbar::setting("mesh_rotation","Choisir la rotation",&r.to_string(),dark,state.inspection.rotation==r,true,Message::Inspect(mesh_viewer::inspection::Event::Rotation(r))));}},
        }
        popup=Some(choices.into());
    }
    if let Some(content)=popup{
        let width:f32=if state.integrity.open||state.settings_open{420.}else{224.};
        let card=container(scrollable(content).height(Length::Shrink)).width(width.min((state.window_width-90.).max(100.))).max_height((state.window_height-156.).max(100.)).padding(8).style(floating_style);
        stack=stack.push(floating(card.into(),px,py,pp));
    }else if has_options{
        let card=container(scrollable(options).height(Length::Shrink)).width(550.0f32.min((state.window_width-90.).max(100.))).max_height((state.window_height-170.).max(100.)).padding(8).style(floating_style);
        let x=if state.dock_placement==DockPlacement::Left{H::Right}else{H::Left};
        stack=stack.push(floating(card.into(),x,V::Top,iced::Padding{top:if state.dock_placement==DockPlacement::Top{68.}else{12.},right:12.,bottom:68.,left:12.}));
    }
    if state.picker.is_some()||(!state.status.is_empty()&&!state.loading){
        let status=if state.picker.is_some(){"Sélection de fichiers…"}else{state.status.as_str()};
        let mut content=row![text(status).size(12)].spacing(6).align_y(iced::Alignment::Center);
        if state.picker.is_none(){content=content.push(toolbar::icon("close","Masquer le message",dark,false,Some(Message::DismissStatus)));}
        let card=container(content).max_width(420).padding(8).style(floating_style);
        stack=stack.push(floating(card.into(),H::Center,V::Top,iced::Padding{top:if state.dock_placement==DockPlacement::Top{68.}else{12.},right:12.,bottom:12.,left:12.}));
    }
    stack.push(floating(dock,dx,dy,iced::Padding::new(10.))).into()
}
pub(crate) fn run(paths:Vec<PathBuf>)->iced::Result{
    #[cfg(windows)]
    unsafe{let _=windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(windows::core::w!("Novalab.NovaViewer"));}
    iced::application(move||{
        // Read the same Windows-user appearance preferences without opening SQLite.
        let db=crate::database::database_path().ok();
        let (mode,accent)=crate::appearance::preferences(db.as_deref());
        let mut state=Utility{dark:crate::appearance::is_dark(&mode),accent,window_width:1024.0,window_height:768.0,..Default::default()};
        let task=load(&mut state,paths.clone());
        (state,task)
    },update,view)
        .title("NovaViewer")
        .default_font(iced::Font::with_name("Segoe UI"))
        .window(iced::window::Settings{icon:iced::window::icon::from_rgba(crate::brand::viewer_rgba(64),64,64).ok(),..Default::default()})
        .theme(|state:&Utility|crate::ui::theme::palette(state.dark,&state.accent))
        .subscription(|_:&Utility|iced::event::listen_with(|event,_,_|match event{
            iced::Event::Window(iced::window::Event::Resized(size))=>Some(Message::WindowResized(size.width,size.height)),
            iced::Event::Window(iced::window::Event::FileDropped(path))=>Some(Message::Load(vec![path])),
            _=>None,
        }))
        .run()
}
#[cfg(test)]
mod tests{
    use super::*;
    fn model(x:f64)->LocalModel{
        LocalModel{path:PathBuf::from(format!("{x}.stl")),name:format!("{x}.stl"),
            mesh:Arc::new(Mesh::new(vec![[x,0.,0.],[x+1.,0.,0.],[x,1.,0.]],vec![[0,1,2]]).unwrap()),
            bytes:100,style:ModelStyle::default()}
    }
    #[test]fn cancelled_picker_preserves_existing_scene(){
        let mut state=Utility{models:vec![model(0.)],picker:Some(Picker::Open),..Default::default()};
        let _=update(&mut state,Message::Picked(Picker::Open,Vec::new()));
        assert!(state.picker.is_none());assert_eq!(state.models.len(),1);
    }
    #[test]fn mixed_media_is_rejected_without_starting_a_job(){
        let mut state=Utility::default();
        let _=load(&mut state,vec![PathBuf::from("a.png"),PathBuf::from("a.stl")]);
        assert!(!state.media_loading);assert!(!state.loading);assert!(state.media.is_none());assert!(!state.status.is_empty());
    }
    #[test]fn stale_media_result_cannot_replace_the_active_content(){
        let mut state=Utility{media_loading:true,media_key:8,..Default::default()};
        let request=media::Request::new(vec![PathBuf::from("a.png")]).unwrap();
        let _=update(&mut state,Message::MediaLoaded(7,request,Err("stale".into())));
        assert!(state.media_loading);assert!(state.status.is_empty());assert!(state.media.is_none());
    }
    #[test]fn stale_picker_result_is_ignored(){
        let mut state=Utility{picker:Some(Picker::Add),..Default::default()};
        let _=update(&mut state,Message::Picked(Picker::Open,vec![PathBuf::from("other.stl")]));
        assert_eq!(state.picker,Some(Picker::Add));assert!(!state.loading);
    }
    #[test]fn dock_labels_shrink_with_available_width(){
        assert_eq!(dock_labels(1500.,false,2),[true;4]);
        assert_eq!(dock_labels(600.,false,0),[false;4]);
        let wide=dock_labels(1100.,false,0);
        let narrow=dock_labels(1100.,true,0);
        assert!(wide.iter().filter(|&&v|v).count()>=narrow.iter().filter(|&&v|v).count());
    }
    #[test]fn dock_labels_only_on_horizontal_edges(){
        assert!(DockPlacement::Bottom.horizontal()&&DockPlacement::Top.horizontal());
        assert!(!DockPlacement::Left.horizontal()&&!DockPlacement::Right.horizontal());
        assert!(mesh_viewer::inspection::Options::default().cube);
    }
    #[test]fn local_assembly_preserves_frame_and_reuses_single_mesh(){
        let a=model(0.);let b=model(20.);
        let (_,single)=assemble(vec![a.clone()]).unwrap();
        assert!(Arc::ptr_eq(&a.mesh,&single.unwrap()));
        let (mut models,scene)=assemble(vec![a,b]).unwrap();
        let scene=scene.unwrap();
        assert_eq!(scene.members.len(),2);
        assert_eq!(scene.positions()[3],[20.,0.,0.]);
        models.remove(0);
        let (_,single)=assemble(models).unwrap();
        assert_eq!(single.unwrap().bounds().min,[20.,0.,0.]);
    }
    #[test]fn picking_requires_one_visible_opaque_model(){
        let mut state=Utility::default();state.models.push(model(0.));
        assert!(state.measurement_available());
        state.models[0].style.opacity=50;assert!(!state.measurement_available());
        state.models[0].style.opacity=100;state.models.push(model(2.));assert!(!state.measurement_available());
    }
    #[test]fn failed_add_does_not_change_live_scene(){
        let state=Utility{models:vec![model(0.)],..Default::default()};
        assert!(append(state.models.clone(),vec![PathBuf::from("nonexistent-novaviewer-test.stl")]).is_err());
        assert_eq!(state.models.len(),1);
    }
}
