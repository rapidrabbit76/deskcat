use super::*;
use gpui::{MouseButton, Pixels, Point, linear_color_stop, linear_gradient, relative, rgba};
use std::{cell::Cell, rc::Rc};

pub struct Number {
    pub channel: usize,
    pub text: String,
}

pub struct Picker {
    hue: f32,
    sat: f32,
    value: f32,
    drag: Option<(bool, Bounds<Pixels>)>,
}

fn hsv(h: f32, s: f32, v: f32) -> [u8; 3] {
    [5., 3., 1.].map(|offset| {
        let k = (h * 6. + offset) % 6.;
        (255. * v * (1. - s * k.min(4. - k).clamp(0., 1.))).round() as u8
    })
}
fn hex([r, g, b]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, r, g, b])
}

impl Picker {
    pub fn new(color: [u8; 3]) -> Self {
        let [r, g, b] = color.map(|v| v as f32 / 255.);
        let value = r.max(g).max(b);
        let diff = value - r.min(g).min(b);
        let hue = if diff == 0. {
            0.
        } else if value == r {
            ((g - b) / diff).rem_euclid(6.)
        } else if value == g {
            (b - r) / diff + 2.
        } else {
            (r - g) / diff + 4.
        } / 6.;
        Self {
            hue,
            sat: if value == 0. { 0. } else { diff / value },
            value,
            drag: None,
        }
    }
    pub fn rgb(&self) -> [u8; 3] {
        hsv(self.hue, self.sat, self.value)
    }
    pub fn move_to(&mut self, p: Point<Pixels>, finish: bool) {
        let Some((hue, b)) = self.drag else {
            return;
        };
        let x = ((p.x - b.origin.x) / b.size.width).clamp(0., 1.);
        if hue {
            self.hue = x;
        } else {
            self.sat = x;
            self.value = 1. - ((p.y - b.origin.y) / b.size.height).clamp(0., 1.);
        }
        if finish {
            self.drag = None;
        }
    }
    fn plane(&self, hue: bool, cx: &Context<Panel>) -> impl IntoElement {
        let rect = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let layout = rect.clone();
        let gradient = |angle, from, to| {
            linear_gradient(
                angle,
                linear_color_stop(from, 0.),
                linear_color_stop(to, 1.),
            )
        };
        let mut area = div().relative().size_full();
        if hue {
            area = area.flex().children((0..6).map(|i| {
                let c = |i| rgb(hex(hsv(i as f32 / 6., 1., 1.)));
                div().flex_1().h_full().bg(gradient(90., c(i), c(i + 1)))
            }));
        } else {
            area = area
                .bg(gradient(
                    90.,
                    rgb(0xffffff),
                    rgb(hex(hsv(self.hue, 1., 1.))),
                ))
                .child(
                    div()
                        .size_full()
                        .bg(gradient(180., rgba(0), rgba(0x000000ff))),
                );
        }
        area = area.child(
            div()
                .absolute()
                .left(relative(if hue { self.hue } else { self.sat }))
                .top(relative(if hue { 0.5 } else { 1. - self.value }))
                .ml(px(-7.))
                .mt(px(-7.))
                .size(px(14.))
                .rounded_full()
                .border_2()
                .border_color(rgb(0xffffff))
                .shadow_md()
                .bg(rgb(hex(if hue {
                    hsv(self.hue, 1., 1.)
                } else {
                    self.rgb()
                }))),
        );
        div()
            .on_children_prepainted(move |b, _, _| layout.set(b[0]))
            .id(if hue { "hue" } else { "saturation" })
            .w_full()
            .h(px(if hue { 20. } else { 155. }))
            .cursor_pointer()
            .child(area)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |panel, e: &gpui::MouseDownEvent, _, cx| {
                    if let Some(picker) = &mut panel.picker {
                        picker.drag = Some((hue, rect.get()));
                        picker.move_to(e.position, false);
                        cx.notify();
                    }
                }),
            )
    }
    pub fn popup(&self, panel: &Panel, cx: &Context<Panel>) -> impl IntoElement {
        let theme = panel.palette;
        let swatches = [
            0x38e4ff, 0x5b86ff, 0xa283ff, 0xff79b2, 0xff524b, 0xffa331, 0xffde70, 0x51e8ad,
            0xffffff, 0x000000,
        ];
        div()
            .id("palette-overlay")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x06111f70))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.picker = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("palette-content")
                    .occlude()
                    .w(px(364.))
                    .rounded_xl()
                    .shadow_lg()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .bg(rgb(theme.surface))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(section("눈 색상"))
                            .child(div().flex_1())
                            .child(
                                div()
                                    .size_5()
                                    .rounded_full()
                                    .bg(rgb(hex(self.rgb())))
                                    .border_1()
                                    .border_color(rgb(theme.track)),
                            )
                            .child(format!("#{:06X}", hex(self.rgb()))),
                    )
                    .child(self.plane(false, cx))
                    .child(self.plane(true, cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(section("추천 색상"))
                            .child(div().flex().justify_between().children(
                                swatches.into_iter().enumerate().map(|(i, color)| {
                                    div()
                                        .id(("swatch", i))
                                        .size(px(26.))
                                        .rounded_full()
                                        .bg(rgb(color))
                                        .border_1()
                                        .border_color(rgb(theme.track))
                                        .cursor_pointer()
                                        .tab_index(0)
                                        .hover(move |s| s.border_2().border_color(rgb(theme.ink)))
                                        .on_click(cx.listener(move |panel, _, _, cx| {
                                            let [_, r, g, b] = color.to_be_bytes();
                                            panel.picker = Some(Self::new([r, g, b]));
                                            cx.notify();
                                        }))
                                }),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(panel.button(cx, "취소", false, |p| p.picker = None))
                            .child(panel.button(cx, "적용", true, Panel::apply_picker)),
                    ),
            )
    }
}

impl Panel {
    pub fn finish_number(&mut self) {
        let Some(edit) = self.edit.take() else { return };
        let Some((id, settings)) = self.devices.connection else {
            return;
        };
        let Some(mut rgb) = settings.color else {
            return;
        };
        if edit.text.is_empty() {
            return;
        }
        let Ok(value) = edit.text.parse::<u8>() else {
            self.error = Some("RGB 값은 0~255 사이로 입력하세요.".into());
            return;
        };
        rgb[edit.channel] = value;
        self.send_color(id, rgb, true);
    }
    pub fn apply_picker(&mut self) {
        if let Some(picker) = self.picker.take()
            && let Some((id, _)) = self.devices.connection
        {
            self.send_color(id, picker.rgb(), true);
        }
    }
    pub fn number(&self, channel: usize, value: String, cx: &Context<Self>) -> impl IntoElement {
        let theme = self.palette;
        let active = self.edit.as_ref().filter(|e| e.channel == channel);
        let shown = active.map_or(value, |e| format!("{}│", e.text));
        div()
            .id(("number", channel))
            .w(px(57.))
            .h(px(25.))
            .flex()
            .items_center()
            .justify_end()
            .px_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(if active.is_some() {
                theme.accent
            } else {
                theme.track
            }))
            .bg(rgb(theme.surface))
            .child(shown)
            .when(self.busy.is_none(), |v| {
                v.cursor_text()
                    .tab_index(0)
                    .focus_visible(move |s| s.border_color(rgb(theme.accent)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |p, _, _, cx| {
                            p.edit = Some(Number {
                                channel,
                                text: String::new(),
                            });
                            cx.notify();
                        }),
                    )
                    .on_mouse_down_out(cx.listener(move |p, _, _, cx| {
                        if p.edit.as_ref().is_some_and(|e| e.channel == channel) {
                            p.finish_number();
                            cx.notify();
                        }
                    }))
                    .on_key_down(cx.listener(move |p, e: &gpui::KeyDownEvent, _, cx| {
                        if p.picker.is_some() {
                            return;
                        }
                        let key = e.keystroke.key.as_str();
                        match key {
                            "enter" | "tab" => {
                                p.finish_number();
                            }
                            "escape" => p.edit = None,
                            "backspace" | "delete" => {
                                if let Some(edit) = &mut p.edit {
                                    edit.text.pop();
                                }
                            }
                            "a" if e.keystroke.modifiers.platform => {
                                p.edit = Some(Number {
                                    channel,
                                    text: String::new(),
                                })
                            }
                            "v" if e.keystroke.modifiers.platform => {
                                if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text())
                                    && text.trim().parse::<u8>().is_ok()
                                {
                                    p.edit = Some(Number {
                                        channel,
                                        text: text.trim().to_owned(),
                                    });
                                }
                            }
                            digit if digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit() => {
                                let input = p.edit.get_or_insert_with(|| Number {
                                    channel,
                                    text: String::new(),
                                });
                                if input.text.len() < 3 {
                                    input.text.push_str(digit);
                                }
                            }
                            _ => return,
                        }
                        cx.notify();
                    }))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn color_plane_includes_grays_and_primary_colors() {
        for color in [
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [56, 228, 255],
            [0, 0, 0],
            [88, 88, 88],
            [255, 255, 255],
        ] {
            assert_eq!(Picker::new(color).rgb(), color);
        }
        let mut p = Picker::new([255, 0, 0]);
        let b = Bounds::new(gpui::point(px(10.), px(10.)), size(px(300.), px(100.)));
        p.drag = Some((true, b));
        p.move_to(gpui::point(px(110.), px(20.)), true);
        assert_eq!(p.rgb(), [0, 255, 0]);
        p.drag = Some((false, b));
        p.move_to(gpui::point(px(0.), px(0.)), false);
        assert_eq!(p.rgb(), [255, 255, 255]);
        p.move_to(gpui::point(px(250.), px(150.)), true);
        assert_eq!(p.rgb(), [0, 0, 0]);
    }
}
