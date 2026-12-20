use super::*;
use gpui::{MouseButton, Pixels, relative};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Red,
    Green,
    Blue,
    Light,
    Offset,
    Size,
    Minutes,
}
impl Field {
    fn range(self) -> (i32, i32) {
        match self {
            Self::Light => (1, 100),
            Self::Offset => (-20, 20),
            Self::Size => (60, 140),
            Self::Minutes => (0, 120),
            _ => (0, 255),
        }
    }
    fn channel(self) -> usize {
        match self {
            Self::Red => 0,
            Self::Green => 1,
            Self::Blue => 2,
            _ => unreachable!(),
        }
    }
    fn value(self, s: Settings) -> i32 {
        match self {
            Self::Light => s.light as i32,
            Self::Offset => s.offset as i32,
            Self::Size => s.personal.unwrap_or_default().size as i32,
            Self::Minutes => s.personal.unwrap_or_default().minutes as i32,
            _ => s.color.unwrap_or(deskcat_core::DEFAULT_COLOR)[self.channel()] as i32,
        }
    }
    fn apply(self, mut s: Settings, value: i32) -> Settings {
        match self {
            Self::Light => s.light = value as u8,
            Self::Offset => s.offset = value as i8,
            Self::Size => {
                if let Some(p) = &mut s.personal {
                    p.size = value as u8;
                }
            }
            Self::Minutes => {
                if let Some(p) = &mut s.personal {
                    p.minutes = value as u8;
                }
            }
            _ => {
                if let Some(color) = s.color.as_mut() {
                    color[self.channel()] = value as u8;
                }
            }
        }
        s
    }
}
pub struct Drag {
    field: Field,
    id: Uuid,
    start: Pixels,
    width: Pixels,
    value: i32,
    last: Option<Instant>,
}
impl Drag {
    pub fn apply(&self, s: Settings) -> Settings {
        self.field.apply(s, self.value)
    }
}
impl Panel {
    pub fn slider(&self, field: Field, s: Settings, cx: &Context<Self>) -> impl IntoElement {
        let (min, max) = field.range();
        let value = field.value(s);
        let ratio = relative((value - min) as f32 / (max - min) as f32);
        let theme = self.palette;
        let (label, fill, reading) = match field {
            Field::Red => ("R", 0xe95058, value.to_string()),
            Field::Green => ("G", 0x189a65, value.to_string()),
            Field::Blue => ("B", 0x397ff4, value.to_string()),
            Field::Light => ("밝기", theme.accent, format!("{value}%")),
            Field::Offset => ("좌우", theme.accent, format!("{value:+} px")),
            Field::Size => ("눈 크기", theme.accent, format!("{value}%")),
            Field::Minutes => (
                "무관심 시간",
                theme.accent,
                if value == 0 {
                    tr("끄기")
                } else {
                    format!("{value} {}", tr("분"))
                },
            ),
        };
        let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let layout = bounds.clone();
        let track = div()
            .on_children_prepainted(move |children, _, _| layout.set(children[0]))
            .id(label)
            .flex_1()
            .flex()
            .items_center()
            .px_2()
            .h(px(30.))
            .rounded_md()
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(6.))
                    .rounded_full()
                    .bg(rgb(theme.track))
                    .child(div().h_full().w(ratio).rounded_full().bg(rgb(fill)))
                    .child(
                        div()
                            .absolute()
                            .left(ratio)
                            .top(px(-5.))
                            .ml(px(-8.))
                            .size(px(16.))
                            .rounded_full()
                            .border_2()
                            .border_color(rgb(fill))
                            .bg(rgb(0xffffff))
                            .shadow_sm(),
                    ),
            )
            .when(self.busy.is_none(), |view| {
                view.cursor_pointer()
                    .tab_index(0)
                    .focus_visible(move |style| style.bg(rgb(theme.selected)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &gpui::MouseDownEvent, _, cx| {
                            let Some((id, _)) = this.devices.connection else {
                                return;
                            };
                            let b = bounds.get();
                            if b.size.width <= px(0.) {
                                return;
                            }
                            this.drag = Some(Drag {
                                field,
                                id,
                                start: b.origin.x,
                                width: b.size.width,
                                value,
                                last: None,
                            });
                            this.adjust(e.position.x, false);
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(move |this, e: &gpui::KeyDownEvent, _, cx| {
                        let step = if e.keystroke.modifiers.shift { 10 } else { 1 };
                        let next = match e.keystroke.key.as_str() {
                            "left" | "down" => value - step,
                            "right" | "up" => value + step,
                            "home" => min,
                            "end" => max,
                            _ => return,
                        };
                        if let Some((id, current)) = this.devices.connection {
                            this.submit(
                                id,
                                field,
                                field.apply(current, next.clamp(min, max)),
                                true,
                            );
                            cx.notify();
                        }
                    }))
            });
        let number = if matches!(field, Field::Red | Field::Green | Field::Blue) {
            self.number(field.channel(), reading, cx).into_any_element()
        } else {
            div()
                .text_right()
                .w(px(57.))
                .child(reading)
                .into_any_element()
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .w(px(if field == Field::Minutes { 86. } else { 48. }))
                    .child(section(label)),
            )
            .child(track)
            .child(number)
    }
    pub fn adjust(&mut self, x: Pixels, finish: bool) {
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        let Some((id, current)) = self.devices.connection.filter(|(i, _)| *i == drag.id) else {
            return;
        };
        let (min, max) = drag.field.range();
        let t = ((x - drag.start) / drag.width).clamp(0., 1.);
        drag.value = min + (t * (max - min) as f32).round() as i32;
        if finish
            || drag
                .last
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(85))
        {
            self.submit(id, drag.field, drag.apply(current), finish);
            drag.last = Some(Instant::now());
        }
        if !finish {
            self.drag = Some(drag);
        }
    }
    fn submit(&mut self, id: Uuid, field: Field, settings: Settings, finish: bool) {
        if !finish && self.sender.len() >= 2 {
            return;
        }
        match field {
            Field::Size => {
                if let Some(p) = settings.personal {
                    let cmd = if finish { "size" } else { "scale" };
                    self.send(Op::Send(id, format!("{cmd} {}", p.size)));
                }
            }
            Field::Minutes => {
                if finish && let Some(p) = settings.personal {
                    self.send(Op::Send(id, format!("attention {}", p.minutes)));
                }
            }
            Field::Light => self.send(Op::Send(id, format!("light {}", settings.light))),
            Field::Offset => self.send(Op::Send(id, format!("offset {}", settings.offset))),
            _ => {
                if let Some(rgb) = settings.color {
                    self.send_color(id, rgb, finish);
                }
            }
        }
    }
    pub fn send_color(&mut self, id: Uuid, [r, g, b]: [u8; 3], save: bool) {
        if !save && self.sender.len() >= 2 {
            return;
        }
        let cmd = if save { "rgb" } else { "tint" };
        self.send(Op::Send(id, format!("{cmd} {r} {g} {b}")));
        if self.error.is_none()
            && self.busy.is_none()
            && let Some((active, s)) = &mut self.devices.connection
            && *active == id
        {
            let color = [r, g, b];
            if s.color != Some(color) {
                s.color = Some(color);
                self.pending_color = Some((color, Instant::now()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_traffic_leaves_space_for_the_final_color() {
        let (tx, rx) = async_channel::bounded(8);
        let mut panel = Panel::new(tx, None);
        let id = Uuid::from_u128(1);
        panel.devices.connection = Some((id, Settings::default()));
        for i in 0..20 {
            panel.send_color(id, [i, 0, 0], false);
        }
        panel.send_color(id, [99, 0, 0], true);
        let mut last = None;
        while let Ok(op) = rx.try_recv() {
            last = Some(op);
        }
        assert!(matches!(last,Some(Op::Send(_,s)) if s=="rgb 99 0 0"));
    }
    #[test]
    fn quick_green_adjustment_preserves_red_before_ble_echo() {
        let (tx, rx) = async_channel::bounded(8);
        let mut panel = Panel::new(tx, None);
        let id = Uuid::from_u128(10);
        panel.devices.connection = Some((id, Settings::default()));
        for (field, x) in [(Field::Red, 202.), (Field::Green, 173.)] {
            panel.drag = Some(Drag {
                field,
                id,
                start: px(0.),
                width: px(255.),
                value: 0,
                last: None,
            });
            panel.adjust(px(x), true);
            if field == Field::Red {
                panel.receive(Event::Settings(
                    id,
                    Settings {
                        color: Some([102, 228, 255]),
                        ..Default::default()
                    },
                ));
            }
        }
        rx.try_recv().unwrap();
        assert!(matches!(rx.try_recv(),Ok(Op::Send(_,c)) if c=="rgb 202 173 255"));
    }
    #[test]
    fn live_drag_clamps_and_commits_without_flooding_or_crossing_devices() {
        let (tx, rx) = async_channel::bounded(8);
        let mut panel = Panel::new(tx, None);
        let id = Uuid::from_u128(10);
        panel.devices.connection = Some((id, Settings::default()));
        let drag = |field| Drag {
            field,
            id,
            start: px(10.),
            width: px(300.),
            value: 0,
            last: None,
        };
        panel.drag = Some(drag(Field::Red));
        panel.adjust(px(-5.), false);
        assert!(matches!(rx.try_recv(),Ok(Op::Send(_,c)) if c=="tint 0 228 255"));
        for i in 1..300 {
            panel.adjust(px(i as f32), false);
        }
        panel.adjust(px(550.), true);
        assert!(matches!(rx.try_recv(),Ok(Op::Send(_,c)) if c=="rgb 255 228 255"));
        assert!(panel.drag.is_none());
        for (field, x, expected) in [
            (Field::Offset, 10., "offset -20"),
            (Field::Offset, 160., "offset 0"),
            (Field::Light, 0., "light 1"),
            (Field::Light, 310., "light 100"),
        ] {
            panel.drag = Some(drag(field));
            panel.adjust(px(x), true);
            assert!(matches!(rx.try_recv(),Ok(Op::Send(_,c)) if c==expected));
        }
        panel.drag = Some(drag(Field::Green));
        panel.devices.connection = Some((Uuid::from_u128(11), Settings::default()));
        panel.adjust(px(35.), true);
        assert!(rx.is_empty());
    }
}
