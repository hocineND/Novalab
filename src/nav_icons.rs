use iced::{Element,widget::image};
use crate::Message;
pub fn icon(key:&str,dark:bool,active:bool)->Element<'static,Message>{
    let color=if active{"#ffffff"}else if dark{"#e6e6e6"}else{"#323232"};
    image(handle(key,color)).width(20).height(20).into()
}
pub fn handle(key:&str,color:&str)->image::Handle{
    // All standard UI colors and glyphs are finite. Lazily retain only used
    // variants, with no SVG string construction on a cache hit.
    use std::{collections::HashMap,sync::{Mutex,OnceLock}};
    type Key=(&'static str,&'static str);
    static CACHE:OnceLock<Mutex<HashMap<Key,image::Handle>>>=OnceLock::new();
    let path=glyph(key);
    let canonical_color=match color{
        "#ffffff"=>Some("#ffffff"),"#e6e6e6"=>Some("#e6e6e6"),
        "#323232"=>Some("#323232"),"#777777"=>Some("#777777"),
        "#999999"=>Some("#999999"),_=>None,
    };
    if let Some(color)=canonical_color{
        let mut cache=CACHE.get_or_init(||Mutex::new(HashMap::new())).lock().unwrap_or_else(|e|e.into_inner());
        if let Some(handle)=cache.get(&(path,color)){return handle.clone();}
        let handle=render(path,color);
        cache.insert((path,color),handle.clone());
        handle
    }else{render(path,color)}
}

fn glyph(key:&str)->&'static str{
    match key{
        "profile_admin"=>"M12 2l9 4v6q0 6-9 10Q3 18 3 12V6zM9 11a3 3 0 1 0 6 0 3 3 0 0 0-6 0M7 17q5-5 10 0",
        "profile_secretary"=>"M5 4h14v18H5zM9 2h6v4H9zM8 11h8M8 15h8M8 19h5",
        "external"=> "M13 3h8v8M21 3l-11 11M10 3H3v18h18v-7",
        "minus"=>"M5 12h14",
        "plus"=>"M5 12h14M12 5v14",
        // Viewer glyphs share the existing themed SVG cache.
        "mesh_view"=>"M3 9V3h6M15 3h6v6M21 15v6h-6M9 21H3v-6M8 8h8v8H8z",
        "mesh_projection"=>"M3 4h7v16H3zM14 4l7 3v10l-7 3z",
        "mesh_rotation"=>"M5 10a7 7 0 1 1 2 7M2 5v6h6M12 9v6M9 12h6",
        "mesh_cube"=>"M3 7l9-5 9 5v10l-9 5-9-5zM3 7l9 5 9-5M12 12v10",
        "mesh_bounds"=>"M3 8l9-5 9 5v8l-9 5-9-5zM3 8l9 5 9-5M12 13v8M12 3v5M3 16l5-3M21 16l-5-3",
        "mesh_axes"=>"M5 19V3M5 19h16M5 19l11-11M2 6l3-3 3 3M18 16l3 3-3 3M12 8h4v4",
        "mesh_backfaces"=>"M3 7l10-4 8 4-10 4zM3 7v10l8 4V11M11 21l10-4V7M6 13l3-1M6 16l3-1M14 15l4-2",
        "mesh_section"=>"M4 7l8-5 8 5v10l-8 5-8-5zM4 7l8 5 8-5M12 12v10M2 13l10-5 10 5-10 5z",
        "mesh_measure"=>"M3 16L16 3l5 5L8 21zM7 12l3 3M10 9l2 2M13 6l3 3",
        "mesh_isolate"=>"M3 9V3h6M15 3h6v6M21 15v6h-6M9 21H3v-6M8 9l4-2 4 2v6l-4 2-4-2zM8 9l4 2 4-2M12 11v6",
        "mesh_wire"=>"M3 8l9-5 9 5v8l-9 5-9-5zM3 8l9 13 9-13M3 8h18M12 3v18M3 16h18",
        "mesh_fit"=>"M3 8V3h5M16 3h5v5M21 16v5h-5M8 21H3v-5M8 8h8v8H8z",
        "mesh_integrity"=>"M3 3h12l6 6v12H3zM15 3v6h6M5 10l5 8 5-8zM15 16l2 2 4-5",
        "mesh_texture"=>"M3 4h18v16H3zM3 15l6-6 5 5 3-3 4 4M16 7h1",
        "mesh_curves"=>"M3 19C6 3 12 3 13 12S19 21 21 5M3 17v4M1 19h4M19 5h4M21 3v4",
        "mesh_colors"=>"M12 3a9 9 0 1 0 0 18h2q3 0 2-3t2-4h1q3-1 2-4a9 9 0 0 0-9-7zM7 10h.1M10 7h.1M15 7h.1M18 10h.1",
        "expand"=>"M3 9V3h6M15 3h6v6M21 15v6h-6M9 21H3v-6",
        "fit_width"=>"M3 5v14M21 5v14M5 12h14M8 9l-3 3 3 3M16 9l3 3-3 3",
        "fit_page"=>"M6 3h12v18H6zM9 6h6M9 18h6",
        "eye"=>"M2 12Q12 -1 22 12Q12 25 2 12zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
        "chevron_up"=>"M6 15l6-6 6 6",
        "chevron_down"=>"M6 9l6 6 6-6",
        "chevron_right"=>"M9 6l6 6-6 6",
        "workflow"=>"M3 3h7v7H3zM14 14h7v7h-7zM10 6h7v8M6 10v7h8",
        "inbox"=>"M3 4h18l2 11v5H1v-5zM1 15h7l2 3h4l2-3h7",
        "layers"=>"M2 7l10-5 10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5",
        "movement"=>"M3 7h18l-4-4M21 7l-4 4M21 17H3l4-4M3 17l4 4",
        "cheque"=>"M2 5h20v14H2zM5 9h8M5 15h5M15 14l2 2 3-4",
        "history"=>"M3 10a9 9 0 1 1 2 8M3 4v6h6M12 7v5l4 2",
        "coins"=>"M9 3a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15 10a6 6 0 1 1-6 8M9 6v6M7 9h4",
        "up"=>"M12 20V4M6 10l6-6 6 6",
        "down"=>"M12 4v16M6 14l6 6 6-6",
        "forward"=>"M4 12h16M14 6l6 6-6 6",
        "login"=>"M14 3h6v18h-6M3 12h12M9 6l6 6-6 6",
        "add"=>"M12 5v14M5 12h14",
        "save"=>"M4 3h13l3 3v15H4zM8 3v6h8V3M8 21v-8h8v8",
        "edit"=>"M4 16L16 4l4 4L8 20H4zM14 6l4 4",
        "share"=>"M7 12l10-6M7 12l10 6M4 12a3 3 0 1 0 6 0 3 3 0 1 0-6 0M14 5a3 3 0 1 0 6 0 3 3 0 1 0-6 0M14 19a3 3 0 1 0 6 0 3 3 0 1 0-6 0",
        "thermal_ticket"=>"M7 8V2h10v6M7 17H3V8h18v9h-4M7 13h10v9l-2-2-3 2-3-2-2 2zM10 15v3M12 15v3M14 15v3M17 10h1",
        "print"=>"M7 9V3h10v6M7 17H3V9h18v8h-4M7 14h10v7H7zM17 11h1",
        "download"=>"M12 3v12M7 10l5 5 5-5M4 16v5h16v-5",
        "copy"=>"M8 8h12v13H8zM4 16V3h12v2",
        "bell"=>"M18 8a6 6 0 0 0-12 0c0 7-3 7-3 9h18c0-2-3-2-3-9M10 21h4",
        "barcode"=>"M3 8V3h5M16 3h5v5M21 16v5h-5M8 21H3v-5M7 7v10M10 7v10M13 7v10M17 7v10",
        "trash"=>"M4 6h16M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7M14 10v7",
        "refresh"=>"M20 8A8 8 0 1 0 20 16M20 3v5h-5",
        "info"=>"M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zM12 10v7M12 6v1",
        "warning"=>"M12 3L22 21H2zM12 9v5M12 17v1",
        "error"=>"M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zM8 8l8 8M16 8l-8 8",
        "check"=>"M4 12l5 5L20 6",
        "close"=>"M5 5l14 14M19 5L5 19",
        "folder_add"=>"M3 5h7l2 3h9v12H3zM3 11h18M12 13v5M9.5 15.5h5",
        "folder" | "open"=>"M3 5h7l2 3h9v12H3zM3 11h18",
        "back"=>"M20 12H4M10 6l-6 6 6 6",
        "search"=>"M10 3a7 7 0 1 0 0 14 7 7 0 1 0 0-14M15 15l6 6",
        "upload"=>"M12 16V4M7 9l5-5 5 5M4 16v5h16v-5",
        "menu"=>"M4 6h16M4 12h16M4 18h16",
        "home"=>"M3 11l9-8 9 8v10h-6v-7H9v7H3z",
        "calendar"=>"M4 5h16v16H4zM4 10h16M8 3v4M16 3v4M8 14h2M14 14h2",
        "users"=>"M8 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM2 21v-3q0-5 6-5t6 5v3M16 4q6 0 6 4t-5 4M16 14q6 0 6 5v2",
        "user"=>"M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21v-3q0-5 8-5t8 5v3z",
        "list"=>"M4 4h16v17H4zM8 8h8M8 12h8M8 16h6",
        "tooth"=>"M5 4q4-3 7 0 3-3 7 0 3 3 0 9l-3 8q-2 2-3-3l-1-3-1 3q-1 5-3 3l-3-8q-3-6 0-9z",
        "truck"=>"M2 5h12v12H2zM14 9h4l4 4v4h-8M6 20a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM18 20a2 2 0 1 0 0-4 2 2 0 0 0 0 4z",
        "catalogue"=>"M3 4h7l2 2 2-2h7v16h-7l-2 2-2-2H3zM12 6v16",
        "stock"=>"M3 7l9-5 9 5v10l-9 5-9-5zM3 7l9 5 9-5M12 12v10",
        "invoice"=>"M5 3h14v18l-3-2-4 2-4-2-3 2zM8 8h8M8 12h8M8 16h5",
        "wallet"=>"M3 5h18v15H3zM3 8h18M15 12h6v5h-6z",
        "price"=>"M3 3h10l8 8-10 10-8-8zM7 7h1",
        "expense"=>"M4 4h16v16H4zM8 12h8",
        "chart"=>"M3 3v18h18M7 17v-6M12 17V6M17 17V9",
        "settings"=>"M12 2l2 3 4 1 1 4 3 2-3 2-1 4-4 1-2 3-2-3-4-1-1-4-3-2 3-2 1-4 4-1zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
        "audit"=>"M5 3h14v18H5zM8 7h8M8 11h8M8 15h5",
        "sun"=>"M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M5 19l2-2M17 7l2-2M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10z",
        "moon"=>"M20 15A9 9 0 0 1 9 4a9 9 0 1 0 11 11z",
        "logout"=>"M10 3H4v18h6M10 12h12M17 7l5 5-5 5",
        _=>"M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zM12 10v7M12 6v1"
    }
}

fn render(path:&str,color:&str)->image::Handle{
    let data=format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path d='{path}' fill='none' stroke='{color}' stroke-width='1.7' stroke-linecap='round' stroke-linejoin='round'/></svg>");
    crate::raster_icons::handle(&data,64,64)
}
