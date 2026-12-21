use iced::widget::{svg, Svg};
use std::collections::HashMap;
use std::sync::OnceLock;

static ICONS: OnceLock<HashMap<&'static str, svg::Handle>> = OnceLock::new();

pub fn icon(name: &str) -> Svg<'static> {
    let handles = ICONS.get_or_init(|| {
        [
            "sidebar", "search", "folder", "compose", "plus", "send", "mic", "copy", "share",
            "file", "refresh", "close", "chevron", "back", "forward", "minus", "maximize", "bolt",
            "shield", "clock", "stop", "more", "settings", "edit", "binary",
        ]
        .into_iter()
        .map(|name| (name, make_handle(name)))
        .collect()
    });
    let handle = handles
        .get(name)
        .or_else(|| handles.get("file"))
        .expect("icon map")
        .clone();
    svg(handle).width(16).height(16)
}

fn make_handle(name: &str) -> svg::Handle {
    let path = match name {
        "sidebar" => "<rect x='2' y='3' width='20' height='18' rx='2'/><path d='M8 3v18'/>",
        "search" => "<circle cx='10.8' cy='10.8' r='6.3'/><path d='m16 16 5 5'/>",
        "folder" => "<path d='M2 7a2 2 0 0 1 2-2h5l2 2h9a2 2 0 0 1 2 2v10H2z'/>",
        "compose" => "<path d='M12 5H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h13a2 2 0 0 0 2-2v-8'/><path d='m10 14 10-10 2 2-10 10-4 1z'/>",
        "plus" => "<path d='M12 4v16M4 12h16'/>",
        "send" => "<path d='M12 20V4m-7 7 7-7 7 7'/>",
        "mic" => "<rect x='9' y='2' width='6' height='12' rx='3'/><path d='M5 11a7 7 0 0 0 14 0M12 18v4m-4 0h8'/>",
        "copy" => "<rect x='8' y='8' width='13' height='13' rx='2'/><path d='M16 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h3'/>",
        "share" => "<path d='M12 16V3m-5 5 5-5 5 5M4 15v5h16v-5'/>",
        "file" => "<path d='M5 2h9l5 5v15H5zM14 2v5h5'/>",
        "refresh" => "<path d='M20 6v5h-5M4 18v-5h5'/><path d='M20 11A8 8 0 0 0 6 6M4 13a8 8 0 0 0 14 5'/>",
        "close" => "<path d='M5 5l14 14M19 5 5 19'/>",
        "chevron" => "<path d='m8 10 4 4 4-4'/>",
        "back" => "<path d='m15 5-7 7 7 7'/>",
        "forward" => "<path d='m9 5 7 7-7 7'/>",
        "minus" => "<path d='M4 12h16'/>",
        "maximize" => "<rect x='4' y='4' width='16' height='16' rx='2'/>",
        "bolt" => "<path d='m13 2-9 12h7l-1 8 10-13h-7z'/>",
        "shield" => "<path d='M12 2 4 5v6c0 5 3.5 8.5 8 11 4.5-2.5 8-6 8-11V5z'/><path d='m9 12 2 2 4-4'/>",
        "clock" => "<circle cx='12' cy='12' r='9'/><path d='M12 7v5l3 2'/>",
        "stop" => "<rect x='5' y='5' width='14' height='14' rx='3'/>",
        "more" => "<circle cx='5' cy='12' r='1'/><circle cx='12' cy='12' r='1'/><circle cx='19' cy='12' r='1'/>",
        "settings" => "<circle cx='12' cy='12' r='3'/><path d='M12 2v3m0 14v3M2 12h3m14 0h3M5 5l2 2m10 10 2 2M19 5l-2 2M7 17l-2 2'/>",
        "edit" => "<path d='m4 20 4-.8L20 7l-3-3L5 16zM15 6l3 3'/>",
        "binary" => "<path d='M5 2h9l5 5v15H5zM14 2v5h5'/><path d='M8 13h8M8 17h8'/>",
        _ => "<circle cx='12' cy='12' r='8'/>",
    };
    let stroke = if name == "shield" {
        "#D97757"
    } else {
        "#52525B"
    };
    let source = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='{stroke}' stroke-width='1.5' stroke-linecap='round' stroke-linejoin='round'>{path}</svg>");
    svg::Handle::from_memory(source.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_lookup_benchmark() {
        let start = std::time::Instant::now();
        for _ in 0..100_000 {
            std::hint::black_box(icon("folder"));
        }
        eprintln!("100000 cached SVG icon widgets: {:?}", start.elapsed());
    }
}
