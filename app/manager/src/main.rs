mod audio;
mod coding;
mod color;
mod desktop;
mod devices;
mod integrations;
mod locale;
mod menu;
mod permissions;
mod preferences;
mod settings;
use desktop::{Desktop, Page};
use locale::tr;
mod radio;
mod slider;
mod theme;
use deskcat_core::{Cat, Command, Eyes, HEIGHT, Settings, WIDTH};
use devices::{Device, Devices};
use gpui::{
    App, Bounds, Context, FontWeight, QuitMode, RenderImage, SharedString, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, img, prelude::*, px, rgb, size,
};
use radio::{Event, Op};
use slider::{Drag, Field};
use std::{path::PathBuf, sync::Arc};
use uuid::Uuid;

struct Panel {
    root_focus: Option<gpui::FocusHandle>,
    desktop: Desktop,
    integrations: integrations::Integrations,
    reactions: coding::Reactions,
    picker: Option<color::Picker>,
    edit: Option<color::Number>,
    mode: theme::Mode,
    palette: theme::Palette,
    collapsed: bool,
    drag: Option<Drag>,
    pending_color: Option<([u8; 3], std::time::Instant)>,
    devices: Devices,
    sender: async_channel::Sender<Op>,
    path: Option<PathBuf>,
    busy: Option<&'static str>,
    error: Option<String>,
    face: String,
    preview: Option<(deskcat_core::Pose, Arc<RenderImage>)>,
    preview_cat: Cat,
    preview_action: String,
}

impl Panel {
    fn new(sender: async_channel::Sender<Op>, path: Option<PathBuf>) -> Self {
        Self {
            root_focus: None,
            desktop: Desktop::default(),
            integrations: Default::default(),
            reactions: Default::default(),
            picker: None,
            edit: None,
            mode: theme::Mode::System,
            palette: theme::LIGHT,
            collapsed: false,
            drag: None,
            pending_color: None,
            devices: Devices::default(),
            sender,
            path,
            busy: None,
            error: None,
            face: String::new(),
            preview: None,
            preview_cat: Cat::new(1),
            preview_action: String::new(),
        }
    }
    fn launch(window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();
        let (sender, events) = radio::start();
        let path = std::env::var_os("HOME")
            .map(|p| PathBuf::from(p).join("Library/Application Support/DeskCat/devices.tsv"));
        let mut panel = Self::new(sender, path);
        if let Some(path) = &panel.path {
            match Devices::load(path) {
                Ok(d) => panel.devices = d,
                Err(e) => {
                    panel.error = Some(format!("목록 읽기 실패: {e}"));
                    panel.path = None;
                }
            }
        }
        cx.spawn(async move |this, cx| {
            while let Ok(event) = events.recv().await {
                if this
                    .update(cx, |panel, cx| {
                        panel.receive(event);
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        panel.start_desktop(window, cx);
        if let Some(dir) = std::env::var_os("HOME") {
            panel.listen(
                &PathBuf::from(dir).join("Library/Application Support/DeskCat/hooks"),
                cx,
            );
        }
        panel.start_integrations(cx);
        panel
    }
    fn persist(&mut self) {
        if let Some(path) = &self.path {
            if let Err(e) = self.devices.save(path) {
                self.error = Some(format!("목록 저장 실패: {e}"));
            }
        } else {
            self.error = Some("기기 목록을 저장할 수 없습니다.".into());
        }
    }
    fn receive(&mut self, event: Event) {
        if let Event::Connected(device, _) = &event
            && self.devices.selected != Some(device.id)
        {
            return;
        }
        if matches!(
            event,
            Event::Connected(..) | Event::Disconnected | Event::Error(_)
        ) {
            self.picker = None;
            self.edit = None;
            self.integrations.reset_link();
            self.desktop.bands = [0; 7];
            self.reactions = Default::default();
        }
        match event {
            Event::Equalizer(id) => {
                if self
                    .devices
                    .connection
                    .is_some_and(|(active, _)| active == id)
                {
                    self.integrations.equalizer = true;
                }
            }
            Event::Reactions(id) => {
                if self
                    .devices
                    .connection
                    .is_some_and(|(active, _)| active == id)
                {
                    self.integrations.supported = true;
                    self.sync_mac();
                }
            }
            Event::Battery(id, mv) => {
                if self
                    .devices
                    .connection
                    .is_some_and(|(active, _)| active == id)
                {
                    self.integrations.battery = Some(mv);
                    self.integrations.supported = true;
                    self.sync_mac();
                }
            }
            Event::Power(on) => {
                self.desktop.power = Some(on);
                self.recheck();
                if on {
                    self.error = None;
                }
            }
            Event::Found(all) => {
                self.recheck();
                if self.desktop.prefs.step == 1
                    && self.desktop.auth == permissions::Bluetooth::Allowed
                {
                    self.step(2);
                }
                self.devices.nearby = all.into_iter().map(|d| (d.id, d.name)).collect();
                self.busy = None;
            }
            Event::Connected(d, s) => {
                self.connected_desktop(d.id);
                self.preview_cat = Cat::new(1);
                self.preview_action.clear();
                self.devices.connected(d, s);
                self.pending_color = None;
                self.face.clear();
                self.busy = None;
                self.persist();
            }
            Event::Disconnected => {
                self.desktop.record("연결 해제됨");
                self.drag = None;
                self.devices.connection = None;
                self.busy = None;
            }
            Event::Settings(id, mut s) => {
                if self
                    .devices
                    .connection
                    .is_some_and(|(active, _)| id == active)
                {
                    if let Some((color, sent)) = self.pending_color {
                        if s.color != Some(color)
                            && sent.elapsed() < std::time::Duration::from_secs(1)
                        {
                            s.color = Some(color);
                        } else {
                            self.pending_color = None;
                        }
                    }
                    self.devices.connection = Some((id, s));
                }
            }
            Event::Face(id, name) => {
                if self
                    .devices
                    .connection
                    .is_some_and(|(active, _)| id == active)
                {
                    self.face = name;
                    self.desktop.face_since = std::time::Instant::now();
                    self.preview_action.clear();
                }
            }
            Event::Error(msg) => {
                self.connection_lost();
                self.drag = None;
                self.busy = None;
                self.devices.connection = None;
                self.error = Some(msg);
            }
        }
    }
    fn send(&mut self, op: Op) {
        if self.busy.is_some() {
            return;
        }
        if matches!(op, Op::Connect(_) | Op::Scan) && !self.allow_bluetooth(matches!(op, Op::Scan))
        {
            return;
        }
        if matches!(op, Op::Disconnect | Op::Connect(_)) && !self.desktop.retrying {
            self.desktop.cancel_retry();
        }
        self.error = None;
        if matches!(op, Op::Connect(_) | Op::Disconnect) {
            self.desktop.bands = [0; 7];
            self.desktop.agent_until = std::time::Instant::now();
            self.integrations.reset_link();
            self.edit = None;
            self.picker = None;
        }
        match &op {
            Op::Connect(d) => {
                self.drag = None;
                self.devices.select(d.id);
                self.busy = Some(if self.devices.saved.contains_key(&d.id) {
                    "연결 중…"
                } else {
                    "페어링 중…"
                });
            }
            Op::Scan => self.busy = Some("검색 중…"),
            Op::Disconnect => {
                self.drag = None;
                self.devices.connection = None;
                self.busy = Some("연결 해제 중…");
            }
            Op::Send(id, _) => {
                if !self
                    .devices
                    .connection
                    .is_some_and(|(active, _)| active == *id)
                {
                    return;
                }
            }
        }
        if self.sender.try_send(op).is_err() {
            self.busy = None;
            self.error = Some("명령을 보내지 못했습니다. 다시 시도하세요.".into());
        }
    }
    fn forget(&mut self, id: Uuid) {
        if self
            .devices
            .connection
            .is_some_and(|(active, _)| active == id)
        {
            self.send(Op::Disconnect);
        }
        self.desktop.cancel_retry();
        if self.desktop.prefs.last.as_deref() == Some(&id.to_string()) {
            self.desktop.prefs.last = None;
            self.save_preferences();
        }
        self.devices.forget(id);
        self.persist();
    }
    fn button(
        &self,
        cx: &Context<Self>,
        label: &str,
        accent: bool,
        action: impl Fn(&mut Self) + 'static,
    ) -> impl IntoElement {
        let theme = self.palette;
        div()
            .id(SharedString::from(label.to_string()))
            .flex()
            .items_center()
            .justify_center()
            .h(px(29.))
            .px(px(10.))
            .rounded(px(7.))
            .bg(rgb(if accent { theme.accent } else { theme.button }))
            .text_color(rgb(if accent { 0x201900 } else { theme.ink }))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .when(self.busy.is_none(), |b| {
                b.cursor_pointer()
                    .tab_index(0)
                    .hover(move |s| s.bg(rgb(theme.hover)).text_color(rgb(theme.ink)))
                    .focus_visible(|s| s.border_2().border_color(rgb(0x49a1fa)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        action(this);
                        cx.notify();
                    }))
            })
            .child(tr(label))
    }
    fn row(&self, id: Uuid, name: &str, nearby: bool, cx: &Context<Self>) -> impl IntoElement {
        let d = Device {
            id,
            name: name.into(),
        };
        let selected = self.devices.selected == Some(id);
        let connected = self.devices.connection.is_some_and(|(i, _)| i == id);
        let tag = if nearby {
            "페어링"
        } else if connected {
            "연결됨"
        } else {
            "연결"
        };
        let short = id.simple().to_string();
        let theme = self.palette;
        div()
            .id(SharedString::from(id.to_string()))
            .flex()
            .items_center()
            .justify_between()
            .gap_1()
            .p_2()
            .rounded_md()
            .when(selected, |b| b.bg(rgb(theme.selected)))
            .when(!connected && self.busy.is_none(), |b| {
                b.tab_index(0)
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(theme.hover)))
                    .focus_visible(move |s| s.border_1().border_color(rgb(theme.accent)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.send(Op::Connect(d.clone()));
                        cx.notify();
                    }))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.to_string()),
                    )
                    .child(theme.sub(&short[..8])),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(rgb(if connected {
                        theme.connected
                    } else {
                        theme.accent
                    }))
                    .child(tr(tag)),
            )
    }
    fn preview(
        &mut self,
        settings: Settings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Arc<RenderImage> {
        let now = self.desktop.started.elapsed().as_millis() as u64;
        let start = now.saturating_sub(self.desktop.face_since.elapsed().as_millis() as u64);
        let cat = &mut self.preview_cat;
        cat.set_offset(settings.offset);
        cat.set_eyes(settings.eyes);
        cat.set_size(settings.personal.unwrap_or_default().size);
        if let Some(color) = settings.color {
            cat.set_color(color);
        }
        let action = if settings.asleep {
            "sleep"
        } else if self.face.is_empty() {
            "idle"
        } else {
            &self.face
        };
        if action != self.preview_action {
            if cat.state(now) == Command::Sleep {
                cat.react(Command::Wake, now);
            }
            cat.react(
                Command::parse(action.as_bytes()).unwrap_or(Command::Idle),
                start,
            );
            self.preview_action = action.into();
        }
        let pose = cat.frame(now);
        if let Some((last, image)) = &self.preview
            && *last == pose
        {
            return image.clone();
        }
        if let Some((_, old)) = self.preview.take() {
            cx.drop_image(old, Some(window));
        }
        let mut raw = vec![0; WIDTH * HEIGHT * 2];
        pose.render(0, &mut raw);
        let pixels = image::RgbaImage::from_fn(WIDTH as u32, HEIGHT as u32, |x, y| {
            let i = (y as usize * WIDTH + x as usize) * 2;
            let c = u16::from_be_bytes([raw[i], raw[i + 1]]);
            image::Rgba([
                ((c & 31) * 255 / 31) as u8,
                (((c >> 5) & 63) * 255 / 63) as u8,
                ((c >> 11) * 255 / 31) as u8,
                255,
            ])
        });
        let image = Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
            pixels
        )]));
        self.preview = Some((pose, image.clone()));
        image
    }
    fn controls(
        &mut self,
        id: Uuid,
        s: Settings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = self.drag.as_ref().map_or(s, |drag| drag.apply(s));
        let image = self.preview(s, window, cx);
        let state = if s.asleep {
            "수면 중"
        } else {
            match self.face.as_str() {
                "happy" => "웃는 중",
                "wink" => "윙크",
                "surprise" => "깜짝!",
                "dizzy" => "어질어질",
                "beg" => "놀아 주세요!",
                "look" => "바라보는 중",
                name => deskcat_core::Gesture::ALL
                    .into_iter()
                    .find(|g| g.name() == name)
                    .map(|g| g.label())
                    .unwrap_or("자율 동작 중"),
            }
        };
        let send = |cmd: String| move |panel: &mut Self| panel.send(Op::Send(id, cmd.clone()));
        let mut shapes = div().flex().flex_wrap().gap_2();
        for (eye, label) in Eyes::ALL
            .into_iter()
            .zip([
                "타원",
                "동그라미",
                "네모",
                "고양이",
                "픽셀",
                "하트",
                "별",
                "다이아",
                "반달",
                "가로형",
            ])
            .take(if s.personal.is_some() { 10 } else { 5 })
        {
            shapes = shapes.child(div().w(px(86.)).child(self.button(
                cx,
                label,
                eye == s.eyes,
                send(format!("eyes {}", eye.name())),
            )));
        }
        let color = if let Some([r, g, b]) = s.color {
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .mb_1()
                        .child(section("눈 색상"))
                        .child(
                            div()
                                .size(px(18.))
                                .rounded_full()
                                .border_1()
                                .border_color(rgb(self.palette.track))
                                .bg(rgb(u32::from_be_bytes([0, r, g, b]))),
                        )
                        .child(self.palette.sub(&format!("#{r:02X}{g:02X}{b:02X}")))
                        .child(div().flex_1())
                        .child(self.button(cx, "팔레트", false, move |panel| {
                            if let Some((_, s)) = panel.devices.connection
                                && let Some(color) = s.color
                            {
                                panel.picker = Some(color::Picker::new(color));
                            }
                        }))
                        .child(self.button(cx, "기본색 복원", false, move |panel| {
                            panel.send_color(id, deskcat_core::DEFAULT_COLOR, true)
                        })),
                )
                .children([Field::Red, Field::Green, Field::Blue].map(|f| self.slider(f, s, cx)))
        } else {
            div().child(
                self.palette
                    .sub("눈 색상을 바꾸려면 기기 펌웨어를 업데이트하세요."),
            )
        };
        let personal = s.personal.map(|p| {
            let hint = if p.minutes == 0 {
                tr("자동 조르기 꺼짐")
            } else {
                format!("{}–{} {}", p.minutes, p.minutes as f32 * 1.5, tr("분"))
            };
            div()
                .flex()
                .flex_col()
                .gap_1()
                .pt_2()
                .border_t_1()
                .border_color(rgb(self.palette.line))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(section("먼저 놀아 달라고 조르기"))
                        .child(self.button(cx, "미리 보기", false, send("beg".into()))),
                )
                .child(self.slider(Field::Minutes, s, cx))
                .child(self.palette.sub(&hint))
        });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_5()
                    .child(
                        div()
                            .w(px(154.))
                            .h(px(132.))
                            .rounded_xl()
                            .overflow_hidden()
                            .bg(rgb(0x000000))
                            .child(img(image).size_full().rounded_xl()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .flex_1()
                            .overflow_hidden()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(px(21.))
                                    .child(self.devices.saved[&id].clone()),
                            )
                            .child(div().text_color(rgb(self.palette.connected)).child(format!(
                                "{} · {}",
                                tr("연결됨"),
                                tr(state)
                            )))
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .mt_2()
                                    .child(self.button(
                                        cx,
                                        if s.asleep { "깨우기" } else { "재우기" },
                                        true,
                                        send(if s.asleep { "wake" } else { "sleep" }.into()),
                                    ))
                                    .child(self.button(cx, "연결 해제", false, |this| {
                                        this.send(Op::Disconnect)
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section("눈 모양"))
                    .child(shapes)
                    .when(s.personal.is_some(), |v| {
                        v.child(self.slider(Field::Size, s, cx))
                    }),
            )
            .child(color)
            .child(
                div()
                    .pt_2()
                    .border_t_1()
                    .border_color(rgb(self.palette.line))
                    .child(self.slider(Field::Light, s, cx))
                    .child(self.slider(Field::Offset, s, cx)),
            )
            .children(personal)
            .child(self.preset_row(id, s, cx))
            .child(
                self.palette
                    .sub("깜빡임 주기와 행동 강도는 기기가 자동으로 조절합니다."),
            )
    }
}
fn section(text: &'static str) -> impl IntoElement {
    div()
        .px_1()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(tr(text))
}
impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.palette = self.mode.palette(window.appearance());
        let focus = self.root_focus.get_or_insert_with(|| cx.focus_handle());
        if window.focused(cx).is_none() {
            window.focus(focus, cx);
        }
        let body = self.screen(window, cx);
        div()
            .track_focus(self.root_focus.as_ref().unwrap())
            .flex()
            .size_full()
            .bg(rgb(self.palette.surface))
            .text_color(rgb(self.palette.ink))
            .text_size(px(14.))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" if this.picker.is_some() => {
                        this.picker = None;
                        cx.notify();
                    }
                    "enter" if this.picker.is_some() => {
                        this.apply_picker();
                        cx.notify();
                    }
                    "tab" if event.keystroke.modifiers.shift => window.focus_prev(cx),
                    "tab" => window.focus_next(cx),
                    "q" if event.keystroke.modifiers.platform => cx.quit(),
                    "," if event.keystroke.modifiers.platform => {
                        this.go(Page::General);
                        cx.notify();
                    }
                    "escape" => {
                        this.back();
                        cx.notify();
                    }
                    "w" if event.keystroke.modifiers.platform => {
                        if menu::resident(cx) {
                            cx.hide();
                        } else {
                            window.remove_window();
                        }
                    }
                    _ => {}
                }
            }))
            .on_mouse_move(cx.listener(|this, e: &gpui::MouseMoveEvent, _, cx| {
                if this.desktop.volume_drag.is_some() {
                    this.move_level(e.position.x, !e.dragging());
                    cx.notify();
                }
                if let Some(picker) = &mut this.picker
                    && e.dragging()
                {
                    picker.move_to(e.position, false);
                    cx.notify();
                }
                if this.drag.is_some() {
                    this.adjust(e.position.x, !e.dragging());
                    cx.notify();
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, e: &gpui::MouseUpEvent, _, cx| {
                    if this.desktop.volume_drag.is_some() {
                        this.move_level(e.position.x, true);
                        cx.notify();
                    }
                    if let Some(picker) = &mut this.picker {
                        picker.move_to(e.position, true);
                        cx.notify();
                    }
                    if this.drag.is_some() {
                        this.adjust(e.position.x, true);
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                gpui::MouseButton::Left,
                cx.listener(|this, e: &gpui::MouseUpEvent, _, cx| {
                    if this.desktop.volume_drag.is_some() {
                        this.move_level(e.position.x, true);
                        cx.notify();
                    }
                    if this.drag.is_some() {
                        this.adjust(e.position.x, true);
                        cx.notify();
                    }
                }),
            )
            .child(body)
            .when_some(self.picker.as_ref(), |v, picker| {
                v.child(picker.popup(self, cx))
            })
    }
}
fn main() {
    if permissions::activate_existing() {
        return;
    }
    let app = gpui_platform::application().with_quit_mode(QuitMode::Explicit);
    app.on_reopen(|cx| {
        menu::show(cx);
    });
    app.run(|cx: &mut App| {
        let resident = menu::install(cx);
        if resident {
            cx.set_activation_policy(gpui::ActivationPolicy::Accessory);
        } else {
            cx.set_activation_policy(gpui::ActivationPolicy::Regular);
            cx.set_quit_mode(QuitMode::LastWindowClosed);
        }
        let minimum = size(px(720.), px(590.));
        let bounds = Bounds::centered(None, size(px(720.), px(780.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(minimum),
                titlebar: Some(TitlebarOptions {
                    title: None,
                    appears_transparent: true,
                    traffic_light_position: Some(gpui::point(px(15.), px(18.))),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |window, cx| {
                {
                    window.on_window_should_close(cx, |_, cx| {
                        if menu::resident(cx) {
                            cx.hide();
                            false
                        } else {
                            true
                        }
                    });
                }
                cx.new(|cx| Panel::launch(window, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::HeadlessAppContext;
    fn click(ctx: &mut HeadlessAppContext, handle: gpui::AnyWindowHandle, x: f32, y: f32) {
        use gpui::{InputEvent, MouseButton, MouseDownEvent, MouseUpEvent, point};
        ctx.update_window(handle, |_, window, cx| {
            let position = point(px(x), px(y));
            window.simulate_mouse_move(position, cx);
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    click_count: 1,
                    position,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    click_count: 1,
                    position,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        ctx.run_until_parked();
    }
    #[test]
    fn reopening_reuses_the_same_panel_and_connection() {
        let mut ctx =
            HeadlessAppContext::new(Arc::new(gpui_platform_apple::AppleTextSystem::new()));
        let id = Uuid::from_u128(7);
        let window = ctx
            .open_window(size(px(720.), px(590.)), |_, cx| {
                cx.new(|_| {
                    let mut panel = Panel::new(async_channel::bounded(1).0, None);
                    panel.devices.select(id);
                    panel.devices.connected(
                        Device {
                            id,
                            name: "Cat".into(),
                        },
                        Settings::default(),
                    );
                    panel
                })
            })
            .unwrap();
        ctx.update(|cx| {
            assert!(menu::show(cx));
            assert!(menu::show(cx));
            assert_eq!(cx.windows().len(), 1);
        });
        ctx.run_until_parked();
        window
            .update(&mut ctx, |panel, _, _| {
                assert_eq!(panel.devices.connection.unwrap().0, id)
            })
            .unwrap();
    }
    #[test]
    fn rgb_input_and_palette_commit_to_the_selected_device() {
        let (tx, rx) = async_channel::bounded(8);
        let mut panel = Panel::new(tx, None);
        let id = Uuid::from_u128(9);
        panel.devices.connection = Some((id, Settings::default()));
        panel.edit = Some(color::Number {
            channel: 1,
            text: "256".into(),
        });
        panel.finish_number();
        assert!(rx.is_empty());
        panel.edit = Some(color::Number {
            channel: 1,
            text: "72".into(),
        });
        panel.finish_number();
        assert!(matches!(rx.try_recv(),Ok(Op::Send(i,cmd)) if i==id&&cmd=="rgb 56 72 255"));
        panel.picker = Some(color::Picker::new([255, 125, 21]));
        panel.apply_picker();
        assert!(matches!(rx.try_recv(),Ok(Op::Send(i,cmd)) if i==id&&cmd=="rgb 255 125 21"));
        assert!(panel.picker.is_none());
    }
    #[test]
    fn edit_color_pick_preset_and_set_idle_time_with_gpui_events() {
        use gpui::{InputEvent, KeyDownEvent, Keystroke};
        let mut ctx = HeadlessAppContext::with_platform(
            Arc::new(gpui_platform_apple::AppleTextSystem::new()),
            Arc::new(()),
            gpui_platform::current_headless_renderer,
        );
        let (tx, rx) = async_channel::bounded(8);
        let id = Uuid::from_u128(5);
        let handle = ctx
            .open_window(size(px(720.), px(780.)), |_, cx| {
                cx.new(|_| {
                    let mut panel = Panel::new(tx, None);
                    panel.desktop.prefs.step = 6;
                    panel.desktop.page = Page::Eyes;
                    panel.devices.select(id);
                    panel.devices.connected(
                        Device {
                            id,
                            name: "Cat".into(),
                        },
                        Settings::default(),
                    );
                    panel
                })
            })
            .unwrap()
            .into();
        ctx.run_until_parked();
        click(&mut ctx, handle, 674., 397.);
        for key in ["1", "2", "3", "enter"] {
            ctx.update_window(handle, |_, win, cx| {
                win.dispatch_event(
                    KeyDownEvent {
                        keystroke: Keystroke::parse(key).unwrap(),
                        is_held: false,
                        prefer_character_input: false,
                    }
                    .to_platform_input(),
                    cx,
                );
            })
            .unwrap();
            ctx.run_until_parked();
        }
        let next = || match rx.try_recv().expect("expected command") {
            Op::Send(i, cmd) => {
                assert_eq!(i, id);
                cmd
            }
            op => panic!("{op:?}"),
        };
        assert_eq!(next(), "rgb 123 228 255");
        click(&mut ctx, handle, 580., 364.);
        click(&mut ctx, handle, 331., 503.);
        click(&mut ctx, handle, 498., 549.);
        assert_eq!(next(), "rgb 255 82 75");
        click(&mut ctx, handle, 315., 622.);
        assert_eq!(next(), "attention 0");
        click(&mut ctx, handle, 626., 622.);
        assert_eq!(next(), "attention 120");
        click(&mut ctx, handle, 626., 321.);
        assert_eq!(next(), "scale 140");
        assert_eq!(next(), "size 140");
    }
    #[test]
    fn gpui_slider_clicks_send_commands_at_the_visible_track() {
        let mut ctx = HeadlessAppContext::with_platform(
            Arc::new(gpui_platform_apple::AppleTextSystem::new()),
            Arc::new(()),
            gpui_platform::current_headless_renderer,
        );
        let (tx, rx) = async_channel::bounded(8);
        let id = Uuid::from_u128(3);
        let handle = ctx
            .open_window(size(px(720.), px(590.)), |_, cx| {
                cx.new(|_| {
                    let mut panel = Panel::new(tx, None);
                    panel.desktop.prefs.step = 6;
                    panel.desktop.page = Page::Eyes;
                    panel.devices.select(id);
                    panel.devices.connected(
                        Device {
                            id,
                            name: "DeskCat".into(),
                        },
                        Settings::default(),
                    );
                    panel
                })
            })
            .unwrap()
            .into();
        ctx.run_until_parked();
        click(&mut ctx, handle, 629., 397.);
        assert!(matches!(rx.try_recv(),Ok(Op::Send(_,s)) if s=="tint 255 228 255"));
        assert!(matches!(rx.try_recv(),Ok(Op::Send(_,s)) if s=="rgb 255 228 255"));
        click(&mut ctx, handle, 269., 508.);
        assert!(matches!(rx.try_recv(),Ok(Op::Send(_,s)) if s=="light 1"));
    }
    #[test]
    fn collapsed_sidebar_and_dark_mode_work_without_a_device() {
        let mut ctx = HeadlessAppContext::with_platform(
            Arc::new(gpui_platform_apple::AppleTextSystem::new()),
            Arc::new(()),
            gpui_platform::current_headless_renderer,
        );
        let handle = ctx
            .open_window(size(px(720.), px(560.)), |_, cx| {
                cx.new(|_| {
                    let mut p = Panel::new(async_channel::bounded(1).0, None);
                    p.desktop.prefs.step = 6;
                    p.desktop.page = Page::General;
                    p
                })
            })
            .unwrap()
            .into();
        ctx.run_until_parked();
        let background = |img: &image::RgbaImage, x| *img.get_pixel(x, img.height() / 2);
        click(&mut ctx, handle, 228., 24.);
        let shot = ctx.capture_screenshot(handle).unwrap();
        assert_eq!(background(&shot, 4), background(&shot, shot.width() - 4));
        click(&mut ctx, handle, 650., 119.);
        let shot = ctx.capture_screenshot(handle).unwrap();
        assert!(background(&shot, 4)[0] < 60);
        click(&mut ctx, handle, 96., 24.);
        let shot = ctx.capture_screenshot(handle).unwrap();
        assert_ne!(background(&shot, 4), background(&shot, shot.width() - 4));
    }
    #[test]
    fn screen_routes_only_to_the_connected_device() {
        let (tx, rx) = async_channel::bounded(4);
        let mut panel = Panel::new(tx, None);
        panel.desktop.auth = permissions::Bluetooth::Allowed;
        let a = Device {
            id: Uuid::from_u128(1),
            name: "Cat-A".into(),
        };
        let b = Device {
            id: Uuid::from_u128(2),
            name: "Cat-B".into(),
        };
        panel.send(Op::Connect(a.clone()));
        assert!(matches!(rx.try_recv(), Ok(Op::Connect(_))));
        panel.receive(Event::Connected(a.clone(), Settings::default()));
        panel.send(Op::Send(a.id, "sleep".into()));
        assert!(matches!(rx.try_recv(),Ok(Op::Send(id,cmd)) if id==a.id&&cmd=="sleep"));
        panel.send(Op::Connect(b.clone()));
        rx.try_recv().unwrap();
        panel.send(Op::Send(a.id, "wake".into()));
        assert!(rx.is_empty());
        panel.receive(Event::Connected(b.clone(), Settings::default()));
        panel.receive(Event::Settings(
            a.id,
            Settings {
                asleep: true,
                ..Settings::default()
            },
        ));
        assert_eq!(panel.devices.connection, Some((b.id, Settings::default())));
        panel.receive(Event::Error("lost".into()));
        assert!(panel.devices.connection.is_none());
        assert_eq!(panel.devices.saved.len(), 2);
    }
    #[test]
    fn wizard_can_skip_bluetooth_without_requesting_it() {
        use gpui::{InputEvent, KeyDownEvent, Keystroke};
        let mut ctx = HeadlessAppContext::with_platform(
            Arc::new(gpui_platform_apple::AppleTextSystem::new()),
            Arc::new(()),
            gpui_platform::current_headless_renderer,
        );
        let (tx, rx) = async_channel::bounded(8);
        let h = ctx
            .open_window(size(px(720.), px(590.)), |_, cx| {
                cx.new(|_| Panel::new(tx, None))
            })
            .unwrap();
        ctx.run_until_parked();
        click(&mut ctx, h.into(), 65., 380.);
        let step = |ctx: &mut HeadlessAppContext| {
            ctx.update_window(h.into(), |root, _, cx| {
                root.downcast::<Panel>()
                    .unwrap()
                    .read(cx)
                    .desktop
                    .prefs
                    .step
            })
            .unwrap()
        };
        assert_eq!(step(&mut ctx), 1);
        ctx.update_window(h.into(), |_, w, cx| {
            w.dispatch_event(
                KeyDownEvent {
                    keystroke: Keystroke::parse("escape").unwrap(),
                    is_held: false,
                    prefer_character_input: false,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        ctx.run_until_parked();
        assert_eq!(step(&mut ctx), 0);
        click(&mut ctx, h.into(), 65., 380.);
        click(&mut ctx, h.into(), 632., 284.);
        assert_eq!(step(&mut ctx), 3);
        assert!(rx.is_empty());
    }
    #[test]
    fn localized_settings_at_minimum_and_default_size() {
        let mut ctx = HeadlessAppContext::with_platform(
            Arc::new(gpui_platform_apple::AppleTextSystem::new()),
            Arc::new(()),
            gpui_platform::current_headless_renderer,
        );
        for (idx, lang) in ["ko", "en", "ja", "zh-Hans", "zh-Hant"]
            .into_iter()
            .enumerate()
        {
            for (height, dark) in [(590., true), (780., false)] {
                locale::set(lang, &[]);
                let handle = ctx
                    .open_window(size(px(720.), px(height)), |_, cx| {
                        cx.new(|_| {
                            let mut p = Panel::new(async_channel::bounded(8).0, None);
                            p.integrations.example();
                            p.desktop.prefs.language = lang.into();
                            p.desktop.auth = permissions::Bluetooth::Denied;
                            p.mode = if dark {
                                theme::Mode::Dark
                            } else {
                                theme::Mode::Light
                            };
                            p
                        })
                    })
                    .unwrap();
                for (step, page) in [
                    (0, Page::Home),
                    (1, Page::Home),
                    (6, Page::Agents),
                    (6, Page::Music),
                    (6, Page::General),
                    (6, Page::Privacy),
                ] {
                    ctx.update_window(handle.into(), |root, _, cx| {
                        root.downcast::<Panel>().unwrap().update(cx, |p, cx| {
                            p.desktop.prefs.step = step;
                            p.desktop.page = page;
                            cx.notify();
                        });
                    })
                    .unwrap();
                    ctx.run_until_parked();
                    let image = ctx.capture_screenshot(handle.into()).unwrap();
                    assert!(
                        image
                            .pixels()
                            .any(|p| p[0] > 240 && p[1] > 170 && p[1] < 220 && p[2] < 60)
                            || matches!(page, Page::Privacy | Page::Music)
                            || step == 1
                    );
                    if let Ok(dir) = std::env::var("DESKCAT_SCREENSHOTS") {
                        image
                            .save(
                                PathBuf::from(dir)
                                    .join(format!("{idx}-{height}-{step}-{page:?}.png")),
                            )
                            .unwrap();
                    }
                }
                ctx.update_window(handle.into(), |_, w, _| w.remove_window())
                    .unwrap();
                ctx.run_until_parked();
            }
        }
        locale::set("ko", &[]);
    }
    #[test]
    fn headless_first_run_and_connected_preview() {
        let mut ctx = HeadlessAppContext::with_platform(
            Arc::new(gpui_platform_apple::AppleTextSystem::new()),
            Arc::new(()),
            gpui_platform::current_headless_renderer,
        );
        for (connected, dark, collapsed, name) in [
            (false, false, false, "pair"),
            (true, false, false, "manager"),
            (true, true, false, "manager-dark"),
            (true, true, true, "manager-compact"),
            (true, true, false, "palette"),
            (true, false, false, "integrations"),
            (true, true, true, "motions"),
            (true, false, false, "eyes-settings"),
            (true, true, false, "agents-dark"),
            (true, false, false, "general"),
        ] {
            let window = ctx
                .open_window(size(px(720.), px(780.)), |_, cx| {
                    cx.new(|_| {
                        let mut panel = Panel::new(async_channel::bounded(1).0, None);
                        if dark {
                            panel.mode = theme::Mode::Dark;
                        }
                        panel.collapsed = collapsed;
                        if connected {
                            panel.desktop.prefs.step = 6;
                        }
                        if matches!(name, "eyes-settings" | "palette") {
                            panel.desktop.page = Page::Eyes;
                        }
                        if name == "general" {
                            panel.desktop.page = Page::General;
                        }
                        if name == "motions" {
                            panel.integrations.supported = true;
                            panel.desktop.page = Page::Motions;
                        }
                        if matches!(name, "integrations" | "agents-dark") {
                            panel.desktop.page = Page::Agents;
                            panel.integrations.battery = Some(3880);
                            panel.integrations.example();
                        }
                        if name == "palette" {
                            panel.picker = Some(color::Picker::new([237, 81, 146]));
                        }
                        let d = Device {
                            id: Uuid::from_u128(0x1acbed937ab940938a8f000012345678),
                            name: "Cat-0916".into(),
                        };
                        panel.receive(Event::Found(vec![d.clone()]));
                        if connected {
                            panel.devices.select(d.id);
                            panel.devices.connected(
                                d,
                                Settings {
                                    color: Some(if dark {
                                        [237, 81, 146]
                                    } else {
                                        deskcat_core::DEFAULT_COLOR
                                    }),
                                    eyes: Eyes::Cat,
                                    ..Settings::default()
                                },
                            );
                        }
                        panel
                    })
                })
                .unwrap();
            ctx.run_until_parked();
            let image = ctx.capture_screenshot(window.into()).unwrap();
            let cyan = image
                .pixels()
                .filter(|p| p[0] < 100 && p[1] > 175 && p[2] > 200)
                .count();
            if let Ok(dir) = std::env::var("DESKCAT_SCREENSHOTS") {
                image
                    .save(PathBuf::from(dir).join(format!("{name}.png")))
                    .unwrap();
            }
            assert!(image.pixels().any(|p| p[0] < 50 && p[3] == 255));
            if matches!(name, "integrations" | "agents-dark" | "general") {
                assert!(
                    image
                        .pixels()
                        .any(|p| p[0] > 245 && p[1] > 175 && p[1] < 215 && p[2] < 40)
                );
            } else if dark {
                assert!(
                    image
                        .pixels()
                        .filter(|p| p[0] > 220 && p[1] < 100 && p[2] > 130)
                        .count()
                        > 500
                );
            } else {
                assert_eq!(cyan > 500, connected);
            }
        }
    }
}
