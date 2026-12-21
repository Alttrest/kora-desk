use iced::widget::{button, container, scrollable};
use iced::{Background, Border, Color};

#[derive(Clone, Copy)]
pub struct Colors {
    pub background: Color,
    pub surface: Color,
    pub raised: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub border: Color,
    pub blue: Color,
    pub bubble: Color,
}

pub fn colors(dark: bool) -> Colors {
    if dark {
        Colors {
            background: Color::from_rgb8(25, 25, 26),
            surface: Color::from_rgb8(30, 30, 31),
            raised: Color::from_rgb8(49, 49, 50),
            text: Color::WHITE,
            muted: Color::from_rgb8(187, 187, 191),
            accent: Color::from_rgb8(217, 119, 87),
            border: Color::from_rgb8(67, 67, 70),
            blue: Color::from_rgb8(78, 136, 238),
            bubble: Color::from_rgb8(51, 51, 52),
        }
    } else {
        Colors {
            background: Color::from_rgb8(248, 248, 247),
            surface: Color::WHITE,
            raised: Color::from_rgb8(236, 236, 233),
            text: Color::from_rgb8(24, 24, 27),
            muted: Color::from_rgb8(82, 82, 91),
            accent: Color::from_rgb8(217, 119, 87),
            border: Color::from_rgb8(234, 234, 234),
            blue: Color::from_rgb8(37, 99, 235),
            bubble: Color::from_rgb8(243, 242, 239),
        }
    }
}

pub fn panel(color: Color, border: Color, radius: f32) -> container::Style {
    container::Style::default()
        .background(color)
        .border(Border::default().color(border).width(1.0).rounded(radius))
}

pub fn button_style(c: Colors, primary: bool, status: button::Status) -> button::Style {
    let fill = if primary {
        if status == button::Status::Hovered {
            Color::from_rgb8(200, 102, 70)
        } else {
            c.accent
        }
    } else if status == button::Status::Hovered {
        c.raised
    } else {
        c.surface
    };
    button::Style {
        background: Some(Background::Color(fill)),
        text_color: if primary { Color::WHITE } else { c.text },
        border: Border::default().rounded(if primary { 18.0 } else { 8.0 }),
        ..button::Style::default()
    }
}

pub fn sidebar_row_style(c: Colors, active: bool, status: button::Status) -> button::Style {
    button::Style {
        background: if active || status == button::Status::Hovered {
            Some(Background::Color(c.raised))
        } else {
            None
        },
        text_color: c.text,
        border: Border::default().rounded(8.0),
        ..button::Style::default()
    }
}

pub fn icon_style(c: Colors, status: button::Status) -> button::Style {
    button::Style {
        background: if status == button::Status::Hovered {
            Some(c.raised.into())
        } else {
            None
        },
        text_color: c.muted,
        border: Border::default().rounded(8.0),
        ..button::Style::default()
    }
}

pub fn scroll_style(theme: &iced::Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: Color::from_rgb8(212, 212, 216).into(),
            border: Border::default().rounded(3.0),
        },
    };
    style.vertical_rail = rail;
    style.horizontal_rail = rail;
    style.gap = None;
    style
}
