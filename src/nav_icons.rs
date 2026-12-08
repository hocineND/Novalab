use iced::{Element,widget::image};
use crate::Message;
pub fn icon(key:&str,dark:bool,active:bool)->Element<'static,Message>{
    let path=match key{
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
    };
    let color=if active{"#ffffff"}else if dark{"#d5e0e7"}else{"#435563"};
    let data=format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path d='{path}' fill='none' stroke='{color}' stroke-width='1.7' stroke-linecap='round' stroke-linejoin='round'/></svg>");
    image(crate::raster_icons::handle(&data,64,64)).width(20).height(20).into()
}
