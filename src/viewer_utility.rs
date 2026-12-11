//! Small local inspection mode, launched with novalab.exe --viewer [model].
//! No application database, dossier access, network, or writes to model files.
use std::{path::PathBuf,sync::Arc};
use iced::{Element,Length,Task};
use iced::widget::{button,column,container,pick_list,row,text};
use crate::mesh_viewer::{self,Mesh,Source,gpu::{self,Camera,DisplayMode,ModelView,Projection,ViewerEvent}};

#[derive(Default)]
struct Utility{
    mesh:Option<Arc<Mesh>>,
    name:String,
    status:String,
    camera:Camera,
    mode:DisplayMode,
    projection:Projection,
    section:mesh_viewer::section::Section,
    measurement:mesh_viewer::measurement::Measurement,
    inspection:mesh_viewer::inspection::Options,
    generation:i64,
    loading:bool,
}
#[derive(Debug,Clone)]
enum Message{
    Open,
    Load(PathBuf),
    Loaded(i64,String,Result<Arc<Mesh>,String>),
    Input(ViewerEvent),
    Mode(DisplayMode),
    Projection(Projection),
    Orient(&'static str),
    Section(mesh_viewer::section::Event),
    Measure(mesh_viewer::measurement::Event),
    Inspect(mesh_viewer::inspection::Event),
    Reset,
}
fn load(state:&mut Utility,path:PathBuf)->Task<Message>{
    state.generation=state.generation.wrapping_add(1);
    let id=state.generation;
    let name=path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
    state.mesh=None;
    state.section=Default::default();
    state.measurement=Default::default();
    state.inspection=Default::default();
    state.name.clear();
    state.loading=true;
    state.status="Chargement du modèle…".into();
    let (tx,rx)=futures_channel::oneshot::channel();
    if std::thread::Builder::new().name("novaviewer-local".into()).spawn(move||{
        let result=Source::read_local(&path).and_then(|source|mesh_viewer::parse(&source)).map(Arc::new);
        let _=tx.send(result);
    }).is_err(){
        state.loading=false;state.status="Chargement indisponible.".into();
        return Task::none();
    }
    Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Chargement interrompu.".into()))},
        move|result|Message::Loaded(id,name.clone(),result))
}
fn update(state:&mut Utility,message:Message)->Task<Message>{
    match message{
        Message::Open=>{
            if let Some(path)=rfd::FileDialog::new().set_title("Ouvrir un modèle 3D")
                .add_filter("Modèles 3D",&["stl","ply","obj"]).pick_file(){
                return load(state,path);
            }
        },
        Message::Load(path)=>return load(state,path),
        Message::Loaded(id,name,result) if id==state.generation=>{
            state.loading=false;
            match result{
                Ok(mesh)=>{
                    state.name=name;state.mesh=Some(mesh);state.camera=Camera::default();
                    state.mode=DisplayMode::Solid;state.status.clear();
                },
                Err(error)=>state.status=error,
            }
        },
        Message::Loaded(..)=>{},
        Message::Input(event)=>{
            if state.mesh.is_some(){
                match event{
                    ViewerEvent::Drag(None,id,dx,dy,pan) if id==state.generation=>state.camera.drag(dx,dy,pan),
                    ViewerEvent::Gesture(None,id,dx,dy,ratio,pan) if id==state.generation=>state.camera.gesture(dx,dy,ratio,pan),
                    ViewerEvent::Wheel(None,id,steps) if id==state.generation=>state.camera.wheel(steps),
                    ViewerEvent::Pick(None,id,hit) if id==state.generation&&state.mode!=DisplayMode::Wireframe=>state.measurement.pick(hit),
                    ViewerEvent::Reset=>state.camera=Camera::default(),
                    _=>{},
                }
            }
        },
        Message::Mode(mode)=>{
            if mode!=DisplayMode::ScanColors||state.mesh.as_ref().is_some_and(|m|m.colors().is_some()){state.mode=mode;if mode==DisplayMode::Wireframe{state.measurement.disable();}}
        },
        Message::Projection(projection)=>state.projection=projection,
        Message::Section(event)=>{state.section.update(event);state.measurement.clear();},
        Message::Measure(event)=>{if state.mesh.is_some()&&state.mode!=DisplayMode::Wireframe{state.measurement.update(event);}},
        Message::Inspect(event)=>{if let mesh_viewer::inspection::Event::Backfaces(_)=event{state.measurement.clear();}state.inspection.update(event);},
        Message::Orient(name)=>state.camera.orient(name),
        Message::Reset=>state.camera=Camera::default(),
    }
    Task::none()
}
fn view(state:&Utility)->Element<'_,Message>{
    let mut toolbar=row![button("Ouvrir…").on_press(Message::Open)].spacing(8).align_y(iced::Alignment::Center);
    let content:Element<'_,Message>=if let Some(mesh)=&state.mesh{
        let mut modes=vec![DisplayMode::Solid,DisplayMode::Wireframe];
        if mesh.colors().is_some(){modes.insert(1,DisplayMode::ScanColors);}
        let current=gpu::current_orientation(state.camera.yaw,state.camera.pitch);
        toolbar=toolbar.push(button("Ajuster (F)").on_press(Message::Reset))
            .push(pick_list(gpu::VIEWS.to_vec(),(current!="Libre").then_some(current),Message::Orient).placeholder("Libre"))
            .push(pick_list(modes,Some(state.mode),Message::Mode))
            .push(pick_list(vec![Projection::Orthographic,Projection::Perspective],Some(state.projection),Message::Projection));
        let surface:Element<'_,ViewerEvent>=iced::widget::shader(ModelView{
            mesh:mesh.clone(),camera:state.camera,owner:None,asset:state.generation,expanded:false,
            mode:state.mode,styles:Vec::new(),projection:state.projection,section:state.section,measurement:state.measurement,inspection:state.inspection,
        }).width(Length::Fill).height(Length::Fill).into();
        let viewport=container(surface.map(Message::Input)).width(Length::Fill).height(Length::Fill)
            .style(|_:&iced::Theme|iced::widget::container::Style{
                background:Some(iced::Color::from_rgb8(26,34,45).into()),..Default::default()
            });
        column![mesh_viewer::inspection::controls(state.inspection,state.mode==DisplayMode::Wireframe).map(Message::Inspect),mesh_viewer::section::controls(state.section).map(Message::Section),mesh_viewer::measurement::controls(state.measurement,state.mode!=DisplayMode::Wireframe).map(Message::Measure),viewport,text(format!("{} · {} sommets · {} faces",state.name,mesh.positions().len(),mesh.triangles().len())).size(13),
            text("Clic droit : rotation · Clic gauche ou milieu : déplacement · Molette : zoom · Unités non confirmées").size(12)]
            .spacing(4).height(Length::Fill).into()
    }else{
        container(text(if state.loading{"Chargement…"}else if state.status.is_empty(){"Ouvrez ou déposez un fichier STL, PLY ou OBJ."}else{&state.status}))
            .center_x(Length::Fill).center_y(Length::Fill).into()
    };
    container(column![toolbar,content].spacing(8).height(Length::Fill)).padding(12)
        .width(Length::Fill).height(Length::Fill).into()
}
pub(crate) fn run(path:Option<PathBuf>)->iced::Result{
    iced::application(move||{
        let mut state=Utility::default();
        let task=path.clone().map_or_else(Task::none,|path|load(&mut state,path));
        (state,task)
    },update,view)
        .title("NovaViewer — Novalab")
        .default_font(iced::Font::with_name("Segoe UI"))
        .theme(|_:&Utility|iced::Theme::Dark)
        .subscription(|_:&Utility|iced::event::listen_with(|event,_,_|match event{
            iced::Event::Window(iced::window::Event::FileDropped(path))=>Some(Message::Load(path)),
            _=>None,
        }))
        .run()
}
