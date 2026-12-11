//! Local inspection mode: novalab.exe --viewer [model ...].
//! No application database, dossier access, network service or model writes.
use std::{path::PathBuf,sync::Arc};
use iced::{Element,Length,Task};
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
enum DockMenu{View,Rotation}
/// Only one native picker may be outstanding. Results identify their intent.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum Picker{Open,Add,Texture}
#[derive(Default)]
struct Utility{
    models:Vec<LocalModel>,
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
    ToggleModels,
    ToggleSettings,
    WindowResized(f32),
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
    Clear,
    Visible(usize,bool),
    Opacity(usize,u8),
    Tint(usize,Tint),
    Isolate(usize),
    ShowAll,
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
fn load(state:&mut Utility,paths:Vec<PathBuf>)->Task<Message>{
    if paths.is_empty(){return Task::none();}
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
    if state.picker.is_some()||state.loading||state.texture_loading{return Task::none();}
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
            dialog.set_title(if kind==Picker::Open{"Ouvrir une nouvelle scène"}else{"Ajouter à la scène actuelle"})
                .add_filter("Modèles 3D",&["stl","ply","obj","dcm"])
                .pick_files().await.map(|files|files.into_iter().map(|f|f.path().to_path_buf()).collect()).unwrap_or_default()
        }
    },move|paths|Message::Picked(kind,paths))
}
fn update(state:&mut Utility,message:Message)->Task<Message>{
    // Keep the scene stable while a dialog is outstanding. Camera actions
    // and ordinary view settings remain responsive; closing the window is
    // still handled by Iced, not by a modal update call.
    if state.picker.is_some()&&matches!(&message,Message::Load(_)|Message::Clear|Message::Remove(_)){
        state.status="Terminez d’abord la sélection de fichiers.".into();
        return Task::none();
    }
    if let Message::WindowResized(width)=&message{state.window_width=*width;return Task::none();}
    if state.loading&&!matches!(&message,Message::Load(_)|Message::Loaded(..)|Message::IntegrityFinished(..)){return Task::none();}
    match message{
        Message::Integrity=>{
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
            if paths.len()>MAX_MODELS{state.status=format!("Sélectionnez au maximum {MAX_MODELS} fichiers.");return Task::none();}
            if kind==Picker::Open&&!state.models.is_empty(){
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
        Message::ToggleModels=>state.models_open=!state.models_open,
        Message::ToggleSettings=>state.settings_open=!state.settings_open,
        Message::WindowResized(_)=>{},
        Message::DockPlacement(placement)=>{state.dock_placement=placement;state.dock_menu=None;},
        Message::DockMenu(menu)=>state.dock_menu=if state.dock_menu==Some(menu){None}else{Some(menu)},
        Message::ToggleTheme=>state.dark=!state.dark,
        Message::Open=>return pick(state,Picker::Open),
        Message::Add=>return pick(state,Picker::Add),
        Message::Load(paths)=>return load(state,paths),
        Message::Loaded(id,result) if id==state.generation=>{
            state.loading=false;
            match result{
                Ok((models,mesh))=>{
                    state.models=models;state.mesh=mesh;state.camera=Camera::default();state.integrity=Default::default();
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
        Message::Clear=>{
            state.models.clear();state.mesh=None;state.integrity=Default::default();state.pending.clear();state.status.clear();state.models_open=false;
            state.texture=None;state.texture_name.clear();state.texture_visible=false;state.texture_loading=false;
            state.generation=state.generation.wrapping_add(1);
            state.camera=Camera::default();state.measurement=Default::default();state.section=Default::default();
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
        Message::ShowAll=>{
            for model in &mut state.models{model.style.visible=true;}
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
        Message::Projection(projection)=>state.projection=projection,
        Message::Section(event)=>{state.section.update(event);if !matches!(event,mesh_viewer::section::Event::Contour){state.measurement.clear();}},
        Message::Measure(event)=>{if state.measurement_available()||(state.models.len()==1&&matches!(event,mesh_viewer::measurement::Event::Millimetres(_))){state.measurement.update(event);}},
        Message::Inspect(event)=>{if let mesh_viewer::inspection::Event::Backfaces(_)=event{state.measurement.clear();}if matches!(event,mesh_viewer::inspection::Event::Rotation(_)){state.dock_menu=None;}state.inspection.update(event);},
        Message::Orient(name)=>{state.camera.orient(name);state.dock_menu=None;},
        Message::Reset=>state.camera=Camera::default(),
    }
    Task::none()
}
fn models_panel(state:&Utility)->Element<'_,Message>{
    let mut list=column![row![text(format!("Modèles ({}/{})",state.models.len(),MAX_MODELS)).width(Length::Fill),
        toolbar::icon("eye","Tout afficher",state.dark,false,Some(Message::ShowAll))].align_y(iced::Alignment::Center)].spacing(8);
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
    container(scrollable(list).height(Length::Fill)).width(215).height(Length::Fill).padding(6).style(crate::ui::theme::panel).into()
}
// Conservative logical-pixel budget: icon buttons are 36px plus gaps;
// labels add text width and padding. Hide labels from secondary to primary
// when space is limited. Keep scrolling as a last resort for icon-only docks.
fn dock_labels(width:f32,models_open:bool,extra_tools:usize)->[bool;4]{
    let available=(width-if models_open{245.0}else{24.0}).max(0.0);
    // 2 scene + 3 camera + 12 standard tools, plus optional curve/texture.
    let mut remaining=available-(17+extra_tools) as f32*38.0-12.0;
    let mut labels=[false;4];
    // Priority: view, projection, rotation, models count.
    for (index,cost) in [(0,68.0),(1,108.0),(2,115.0),(3,74.0)]{
        if remaining>=cost{labels[index]=true;remaining-=cost;}
    }
    labels
}
fn view(state:&Utility)->Element<'_,Message>{
    let dark=state.dark;
    let can_pick=!state.loading&&!state.texture_loading&&state.picker.is_none();
    let file_bar=row![
        toolbar::icon("folder","Ouvrir une scène indépendante",dark,false,can_pick.then_some(Message::Open)),
        text(format!("NovaViewer · {}",state.models.len())).size(15).width(Length::Fill),
        toolbar::icon("settings","Options d’affichage",dark,state.settings_open,Some(Message::ToggleSettings)),
        toolbar::icon("close","Fermer tous les modèles",dark,false,(!state.loading&&state.picker.is_none()&&!state.models.is_empty()).then_some(Message::Clear))
    ].spacing(3).align_y(iced::Alignment::Center);
    let content:Element<'_,Message>=if state.loading{
        container(text("Chargement de la scène…")).center_x(Length::Fill).center_y(Length::Fill).into()
    }else if let Some(mesh)=&state.mesh{
        let tool_state=toolbar::State{
            camera:state.camera,mode:state.mode,projection:state.projection,inspection:state.inspection,
            section:state.section,measurement:state.measurement,can_measure:state.measurement_available(),
            has_colors:mesh.colors().is_some(),has_curves:!mesh.curves().is_empty(),has_texture:mesh.embedded_texture().is_some(),integrity_open:state.integrity.open,dark,
        };
        let horizontal=state.dock_placement.horizontal();
        let labels=if horizontal{dock_labels(state.window_width,state.models_open,usize::from(tool_state.has_curves)+usize::from(tool_state.has_texture))}else{[false;4]};
        let orientation=mesh_viewer::gpu::current_orientation(state.camera.yaw,state.camera.pitch);
        let view_label=if orientation=="Libre"{"Vue libre"}else{orientation};
        let projection_label=state.projection.to_string();
        let rotation_label=state.inspection.rotation.to_string();
        let models_label=format!("Modèles ({})",state.models.len());
        let scene_items=vec![
            toolbar::icon("folder_add","Ajouter un modèle à cette scène",dark,false,(can_pick&&state.models.len()<MAX_MODELS).then_some(Message::Add)),
            toolbar::setting("list","Afficher / masquer les modèles",&models_label,dark,state.models_open,labels[3],Message::ToggleModels),
        ];
        let camera_items=vec![
            toolbar::setting("mesh_view","Choisir une vue",view_label,dark,state.dock_menu==Some(DockMenu::View),labels[0],Message::DockMenu(DockMenu::View)),
            toolbar::setting("mesh_projection","Changer de projection",&projection_label,dark,state.projection==Projection::Perspective,labels[1],Message::Projection(if state.projection==Projection::Orthographic{Projection::Perspective}else{Projection::Orthographic})),
            toolbar::setting("mesh_rotation","Choisir la rotation",&rotation_label,dark,state.dock_menu==Some(DockMenu::Rotation),labels[2],Message::DockMenu(DockMenu::Rotation)),
        ];
        let tools:Vec<Element<'_,Message>>=toolbar::dock_items(tool_state).into_iter().map(|item|item.map(Message::Toolbar)).collect();
        let dock:Element<'_,Message>=if horizontal{
            let items=scene_items.into_iter().chain(camera_items).chain(tools);
            container(crate::ui::horizontal(row(items).spacing(2).align_y(iced::Alignment::Center))).width(Length::Fill).padding(3).style(crate::ui::theme::panel).into()
        }else{
            let items=scene_items.into_iter().chain(camera_items).chain(tools);
            container(scrollable(column(items).spacing(2)).height(Length::Fill)).width(48).height(Length::Fill).padding(3).style(crate::ui::theme::panel).into()
        };
        let options=toolbar::context(tool_state).map(Message::Toolbar);
        let surface:Element<'_,ViewerEvent>=iced::widget::shader(ModelView{
            mesh:mesh.clone(),camera:state.camera,owner:None,asset:state.generation,expanded:false,
            mode:state.mode,styles:state.models.iter().map(|m|m.style).collect(),projection:state.projection,
            section:state.section,measurement:state.measurement,inspection:state.inspection,
            texture:if state.texture.is_some(){if state.texture_visible{state.texture.clone()}else{None}}else if state.inspection.textures{mesh.embedded_texture()}else{None},
        }).width(Length::Fill).height(Length::Fill).into();
        let viewport=toolbar::viewport(surface.map(Message::Input),state.inspection.cube.then(||toolbar::cube(state.camera).map(Message::Toolbar)),Length::Fill,dark);
        let work:Element<'_,Message>=match state.dock_placement{
            DockPlacement::Top=>column![dock,viewport].spacing(4).height(Length::Fill).into(),
            DockPlacement::Bottom=>column![viewport,dock].spacing(4).height(Length::Fill).into(),
            DockPlacement::Left=>row![dock,viewport].spacing(4).height(Length::Fill).into(),
            DockPlacement::Right=>row![viewport,dock].spacing(4).height(Length::Fill).into(),
        };
        let mut workspace=column![work].spacing(4).height(Length::Fill);
        if state.section.contour_active(){
            let styles:Vec<_>=state.models.iter().map(|m|m.style).collect();
            workspace=workspace.push(mesh_viewer::contour::view(mesh.clone(),state.section,&styles).map(Message::Section));
        }
        let mut panel=column![].spacing(4).height(Length::Fill);
        match state.dock_menu{
            Some(DockMenu::View)=>{
                let mut views=row![text("Vue").size(12)].spacing(4).align_y(iced::Alignment::Center);
                for name in mesh_viewer::gpu::VIEWS{views=views.push(toolbar::setting("mesh_view",name,name,dark,orientation==name,true,Message::Orient(name)));}
                panel=panel.push(crate::ui::horizontal(views));
            },
            Some(DockMenu::Rotation)=>{
                let mut modes=row![text("Rotation").size(12)].spacing(4).align_y(iced::Alignment::Center);
                for rotation in mesh_viewer::inspection::Rotation::ALL{modes=modes.push(toolbar::setting("mesh_rotation","Choisir la rotation",&rotation.to_string(),dark,state.inspection.rotation==rotation,true,Message::Inspect(mesh_viewer::inspection::Event::Rotation(rotation))));}
                panel=panel.push(crate::ui::horizontal(modes));
            },
            None=>{}
        }
        if state.inspection.axes||state.section.active()||state.measurement.enabled{panel=panel.push(options);}
        if state.models.len()==1&&mesh.uv().is_some(){
            let mut bar=row![toolbar::icon("mesh_texture","Choisir une image de texture UV",dark,false,can_pick.then_some(Message::OpenTexture)),
                text(if state.texture_loading{"Chargement de la texture…"}else if state.texture_name.is_empty(){"Texture UV : choisir PNG / JPEG"}else{state.texture_name.as_str()}).size(12)].spacing(4).align_y(iced::Alignment::Center);
            if state.texture.is_some(){
                bar=bar.push(toolbar::icon("eye","Afficher / masquer la texture",dark,state.texture_visible,Some(Message::ToggleTexture)))
                    .push(toolbar::icon("close","Retirer la texture",dark,false,Some(Message::ClearTexture)));
            }
            panel=panel.push(bar);
        }
        if state.integrity.open{panel=panel.push(mesh_viewer::integrity::panel(&state.integrity));}
        if mesh.control_polygon{panel=panel.push(text("DCM : points de contrôle reliés, courbe exacte non garantie.").size(12));}
        if mesh.texture_warning{panel=panel.push(text("Certaines textures DCM ne sont pas affichées (format ou scène multiple).").size(12));}
        if mesh.curve_warning{panel=panel.push(text("Certaines courbes ou surfaces libres ne sont pas prises en charge.").size(12));}
        if state.inspection.bounds{panel=panel.push(toolbar::dimensions(mesh,state.measurement).map(Message::Toolbar));}
        let mut work=row![workspace].spacing(6).height(Length::Fill);
        if state.models_open{work=work.push(models_panel(state));}
        panel.push(work)
            .push(text(format!("{} modèle(s) · {} sommets · {} faces",state.models.len(),mesh.positions().len(),mesh.triangles().len())).size(13))
            .push(text("Clic droit : rotation · Clic gauche ou milieu : déplacement · Molette : zoom").size(12)).into()
    }else{
        container(text("Ouvrez ou déposez un ou plusieurs fichiers STL, PLY, OBJ ou DCM dentaire."))
            .center_x(Length::Fill).center_y(Length::Fill).into()
    };
    let mut panel=column![file_bar].spacing(5).height(Length::Fill);
    if state.settings_open{
        panel=panel.push(row![
            toolbar::icon(if dark{"sun"}else{"moon"},"Changer le thème pour cette session",dark,false,Some(Message::ToggleTheme)),
            text("Dock").size(12),
            pick_list(DockPlacement::ALL.to_vec(),Some(state.dock_placement),Message::DockPlacement)
        ].spacing(6).align_y(iced::Alignment::Center));
    }
    panel=panel.push(content);
    if state.picker.is_some(){panel=panel.push(text("Sélection de fichiers…").size(12));}
    else if !state.status.is_empty(){panel=panel.push(text(state.status.as_str()).size(13));}
    container(panel).padding(6).width(Length::Fill).height(Length::Fill).into()
}
pub(crate) fn run(paths:Vec<PathBuf>)->iced::Result{
    #[cfg(windows)]
    unsafe{let _=windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(windows::core::w!("Novalab.NovaViewer"));}
    iced::application(move||{
        // Read the same Windows-user appearance preferences without opening SQLite.
        let db=crate::database::database_path().ok();
        let (mode,accent)=crate::appearance::preferences(db.as_deref());
        let mut state=Utility{dark:crate::appearance::is_dark(&mode),accent,window_width:1024.0,..Default::default()};
        let task=load(&mut state,paths.clone());
        (state,task)
    },update,view)
        .title("NovaViewer")
        .default_font(iced::Font::with_name("Segoe UI"))
        .window(iced::window::Settings{icon:iced::window::icon::from_rgba(crate::brand::viewer_rgba(64),64,64).ok(),..Default::default()})
        .theme(|state:&Utility|crate::ui::theme::palette(state.dark,&state.accent))
        .subscription(|_:&Utility|iced::event::listen_with(|event,_,_|match event{
            iced::Event::Window(iced::window::Event::Resized(size))=>Some(Message::WindowResized(size.width)),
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
