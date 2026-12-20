use gpui::{WindowAppearance, div, prelude::*, px, rgb};

#[derive(Clone, Copy, Default)]
pub enum Mode {
    #[default]
    System,
    Light,
    Dark,
}
impl Mode {
    pub fn palette(self, appearance: WindowAppearance) -> Palette {
        if matches!(self, Self::Dark)
            || matches!(self, Self::System)
                && matches!(
                    appearance,
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                )
        {
            DARK
        } else {
            LIGHT
        }
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub surface: u32,
    pub rail: u32,
    pub ink: u32,
    pub muted: u32,
    pub button: u32,
    pub hover: u32,
    pub selected: u32,
    pub line: u32,
    pub accent: u32,
    pub connected: u32,
    pub error: u32,
    pub track: u32,
}
pub const LIGHT: Palette = Palette {
    surface: 0xf6f6f7,
    rail: 0xececee,
    ink: 0x1e1e20,
    muted: 0x606065,
    button: 0xe4e4e6,
    hover: 0xd8d8db,
    selected: 0xdcdcdf,
    line: 0xdadadd,
    accent: 0xffc400,
    connected: 0x08644e,
    error: 0x982b24,
    track: 0xc7d4e2,
};
const DARK: Palette = Palette {
    surface: 0x1e1e1f,
    rail: 0x1b1b1c,
    ink: 0xf4f4f5,
    muted: 0xb2b2b6,
    button: 0x38383a,
    hover: 0x424244,
    selected: 0x303032,
    line: 0x38383a,
    accent: 0xffc400,
    connected: 0x73e6be,
    error: 0xffa99e,
    track: 0x58585b,
};
impl Palette {
    pub fn sub(self, text: &str) -> impl IntoElement {
        div()
            .text_size(px(13.))
            .text_color(rgb(self.muted))
            .child(crate::tr(text))
    }
}
