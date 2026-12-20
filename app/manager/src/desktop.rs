use super::*;
use permissions::{Bluetooth, Login};
use preferences::Preferences;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Devices,
    Eyes,
    Motions,
    Music,
    Agents,
    General,
    Privacy,
    About,
}
impl Page {
    const ALL: [Self; 9] = [
        Self::Home,
        Self::Devices,
        Self::Eyes,
        Self::Motions,
        Self::Music,
        Self::Agents,
        Self::General,
        Self::Privacy,
        Self::About,
    ];
    pub fn label(self) -> &'static str {
        [
            "홈",
            "기기",
            "눈 꾸미기",
            "모션",
            "음악",
            "에이전트",
            "일반",
            "권한 및 진단",
            "앱 정보",
        ][self as usize]
    }
    fn icon(self) -> &'static str {
        ["⌂", "▣", "◉", "✧", "♫", "⌘", "⚙", "◎", "ⓘ"][self as usize]
    }
}

pub struct Desktop {
    pub page: Page,
    pub prefs: Preferences,
    pub active: bool,
    pub audio_verified: bool,
    pub power: Option<bool>,
    pub auth: Bluetooth,
    pub login: Login,
    pub readonly: bool,
    pub recent: VecDeque<(&'static str, Instant)>,
    pub bands: [u8; 7],
    pub agent_until: Instant,
    pub agent: usize,
    pub confirm: bool,
    pub copied: bool,
    pub notice: Option<String>,
    pub volume_drag: Option<(bool, f32, f32)>,
    pub started: Instant,
    pub face_since: Instant,
    pub retries: u8,
    pub retrying: bool,
    pub due: Option<(Uuid, Instant)>,
    previous: Vec<Page>,
    next: Vec<Page>,
    pub languages: Vec<String>,
    pub live: bool,
}
impl Default for Desktop {
    fn default() -> Self {
        Self {
            page: Page::Home,
            prefs: Preferences::default(),
            active: false,
            audio_verified: false,
            power: None,
            auth: Bluetooth::Unknown,
            login: Login::Unsupported,
            readonly: false,
            recent: VecDeque::new(),
            bands: [0; 7],
            agent_until: Instant::now(),
            agent: 0,
            confirm: false,
            copied: false,
            notice: None,
            volume_drag: None,
            started: Instant::now(),
            face_since: Instant::now(),
            retries: 0,
            retrying: false,
            due: None,
            previous: vec![],
            next: vec![],
            languages: vec![],
            live: false,
        }
    }
}
impl Desktop {
    pub fn cancel_retry(&mut self) {
        self.retries = 0;
        self.due = None;
        self.retrying = false;
    }
    pub fn record(&mut self, label: &'static str) {
        self.recent.push_front((label, Instant::now()));
        self.recent.truncate(30);
    }
    pub fn bluetooth_label(&self) -> &'static str {
        match self.auth {
            Bluetooth::Denied => "접근 거부됨",
            Bluetooth::Restricted => "접근 제한됨",
            Bluetooth::Unknown => "권한 확인 전",
            Bluetooth::Allowed => {
                if self.power == Some(false) {
                    "Bluetooth 꺼짐"
                } else {
                    "허용됨"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn onboarding_denial_and_cancelled_retry_never_scan() {
        let (tx, rx) = async_channel::bounded(8);
        let mut p = Panel::new(tx, None);
        assert_eq!(p.desktop.prefs.step, 0);
        assert!(rx.is_empty());
        for auth in [Bluetooth::Denied, Bluetooth::Restricted] {
            p.desktop.auth = auth;
            p.send(Op::Scan);
            assert_eq!(p.desktop.prefs.step, 1);
            assert!(rx.is_empty());
        }
        p.desktop.auth = Bluetooth::Unknown;
        p.send(Op::Scan);
        assert!(matches!(rx.try_recv(), Ok(Op::Scan)));
        p.desktop.auth = Bluetooth::Allowed;
        p.receive(Event::Found(vec![]));
        assert_eq!(p.desktop.prefs.step, 2);
        let id = Uuid::from_u128(86);
        p.devices.select(id);
        p.receive(Event::Connected(
            Device {
                id,
                name: "Test".into(),
            },
            Settings::default(),
        ));
        assert_eq!(p.desktop.prefs.step, 3);
        p.receive(Event::Error("lost".into()));
        assert_eq!(p.desktop.due.unwrap().0, id);
        p.forget(id);
        assert!(p.desktop.due.is_none());
        for _ in 0..40 {
            p.desktop.record("기기 연결됨");
        }
        assert_eq!(p.desktop.recent.len(), 30);
    }
    #[test]
    fn retry_stops_after_five_attempts_and_permission_loss() {
        let (tx, _rx) = async_channel::bounded(8);
        let mut p = Panel::new(tx, None);
        let id = Uuid::from_u128(22);
        p.devices.saved.insert(id, "cat".into());
        p.devices.select(id);
        p.desktop.auth = Bluetooth::Allowed;
        for _ in 0..5 {
            p.connection_lost();
            assert!(p.desktop.due.take().is_some());
        }
        p.connection_lost();
        assert!(p.desktop.due.is_none());
        p.desktop.cancel_retry();
        p.desktop.auth = Bluetooth::Denied;
        p.connection_lost();
        assert!(p.desktop.due.is_none());
    }
    #[test]
    fn hidden_completion_still_ends_work() {
        let (tx, rx) = async_channel::bounded(8);
        let mut p = Panel::new(tx, None);
        let id = Uuid::from_u128(1);
        p.devices.connection = Some((id, Settings::default()));
        p.integrations.supported = true;
        p.desktop.prefs.events[0][3] = false;
        p.coding_event("claude start", Duration::ZERO);
        rx.try_recv().unwrap();
        p.coding_event("claude done", Duration::from_secs(5));
        assert!(p.integrations.work.is_none());
        assert!(matches!(rx.try_recv(),Ok(Op::Send(_,s)) if s=="agent claude stop"));
    }
}

impl Panel {
    pub fn save_preferences(&mut self) {
        if self.desktop.readonly {
            return;
        }
        self.desktop.prefs.integrations = self.integrations.prefs();
        self.desktop.prefs.theme = self.mode as u8;
        if let Some(dir) = self.path.as_deref().and_then(|p| p.parent())
            && let Err(e) = self.desktop.prefs.save(dir)
        {
            self.error = Some(format!("{} {e}", tr("설정을 저장하지 못했습니다.")));
        }
    }
    pub fn start_desktop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.desktop.live = true;
        self.desktop.active = window.is_window_active();
        self.desktop.languages = permissions::preferred_languages();
        if let Some(dir) = self.path.as_deref().and_then(|p| p.parent()) {
            match Preferences::load(dir, !self.devices.saved.is_empty()) {
                Ok(p) => self.desktop.prefs = p,
                Err(_) => self.desktop.readonly = true,
            }
        }
        self.mode = [theme::Mode::System, theme::Mode::Light, theme::Mode::Dark]
            [self.desktop.prefs.theme as usize];
        self.integrations.restore(self.desktop.prefs.integrations);
        self.change_language(cx);
        self.recheck();
        if !self.desktop.prefs.resident {
            menu::set_resident(cx, false);
        }
        if self.desktop.prefs.resident && !menu::resident(cx) {
            self.desktop.prefs.hidden = false;
            self.desktop.prefs.resident = false;
            self.error = Some("메뉴 막대를 사용할 수 없습니다.".into());
        }
        if self.desktop.prefs.step == 6 {
            if self.desktop.auth != Bluetooth::Allowed {
                self.desktop.page = Page::Privacy;
            } else if self.desktop.prefs.connect
                && let Some(device) = self.last_device()
            {
                self.send(Op::Connect(device));
            }
            if self.desktop.prefs.hidden
                && menu::resident(cx)
                && self.desktop.auth == Bluetooth::Allowed
            {
                self.desktop.active = false;
                cx.defer(|cx| cx.hide());
            }
        }
        cx.observe_window_activation(window, |p, w, cx| {
            p.desktop.active = w.is_window_active();
            if p.desktop.active {
                p.recheck();
                p.change_language(cx);
                cx.notify();
            }
        })
        .detach();
    }
    fn last_device(&self) -> Option<Device> {
        let id = self.desktop.prefs.last.as_ref()?.parse().ok()?;
        Some(Device {
            id,
            name: self.devices.saved.get(&id)?.clone(),
        })
    }
    pub fn change_language(&mut self, cx: &mut Context<Self>) {
        locale::set(&self.desktop.prefs.language, &self.desktop.languages);
        if self.desktop.live {
            menu::translate(cx, &tr("DeskCat 관리 창 열기"), &tr("DeskCat 종료"));
        }
    }
    pub fn recheck(&mut self) {
        if !self.desktop.live {
            return;
        }
        self.desktop.auth = permissions::bluetooth();
        self.desktop.login = permissions::login();
        if self.desktop.auth != Bluetooth::Allowed {
            self.desktop.cancel_retry();
            self.desktop.power = None;
        }
    }
    pub fn allow_bluetooth(&mut self, scan: bool) -> bool {
        self.recheck();
        if self.desktop.auth == Bluetooth::Allowed
            || (scan && self.desktop.auth == Bluetooth::Unknown)
        {
            return true;
        }
        if self.desktop.prefs.step < 6 {
            self.step(1);
        } else {
            self.go(Page::Privacy);
        }
        false
    }
    pub fn connected_desktop(&mut self, id: Uuid) {
        self.desktop.cancel_retry();
        self.desktop.record("기기 연결됨");
        self.desktop.power = Some(true);
        self.desktop.prefs.last = Some(id.to_string());
        if self.desktop.prefs.step == 2 {
            self.step(3);
        } else if self.desktop.page == Page::Devices {
            self.go(Page::Home);
        }
        self.save_preferences();
    }
    pub fn connection_lost(&mut self) {
        self.recheck();
        if self.devices.connection.is_some() {
            self.desktop.record("기기 연결 끊김");
        }
        if self.desktop.auth != Bluetooth::Allowed
            || self.desktop.power == Some(false)
            || !self.desktop.prefs.retry
            || self.desktop.retries >= 5
            || self.busy == Some("검색 중…")
        {
            return;
        }
        if let Some(id) = self.devices.selected
            && self.devices.saved.contains_key(&id)
            && self.busy != Some("연결 해제 중…")
        {
            self.desktop.due = Some((
                id,
                Instant::now() + Duration::from_secs(2 << self.desktop.retries),
            ));
            self.desktop.retries += 1;
        }
    }
    pub fn desktop_tick(&mut self, cx: &mut Context<Self>) {
        if let Some((id, due)) = self.desktop.due
            && Instant::now() >= due
            && self.busy.is_none()
        {
            self.desktop.due = None;
            if self.devices.selected == Some(id)
                && self.devices.connection.is_none()
                && let Some(name) = self.devices.saved.get(&id).cloned()
            {
                self.desktop.retrying = true;
                self.send(Op::Connect(Device { id, name }));
                self.desktop.retrying = false;
                cx.notify();
            }
        }
    }
    pub fn visible_updates(&self) -> bool {
        self.desktop.active
            && (!self.desktop.live || permissions::is_visible())
            && matches!(
                self.desktop.page,
                Page::Home | Page::Motions | Page::Music | Page::Agents | Page::Privacy
            )
    }
    pub fn step(&mut self, step: u8) {
        self.desktop.prefs.step = step.min(6);
        self.desktop.page = Page::Home;
        self.desktop.previous.clear();
        self.desktop.next.clear();
        self.desktop.confirm = false;
        self.save_preferences();
        if step == 0 {
            self.integrations.capture = None;
            self.integrations.level = 0;
            self.desktop.bands = [0; 7];
        }
    }
    fn select_page(&mut self, page: Page) {
        self.desktop.page = page;
        self.desktop.confirm = false;
        self.desktop.copied = false;
        self.desktop.notice = None;
        self.picker = None;
        self.edit = None;
        self.drag = None;
        self.desktop.volume_drag = None;
        if page == Page::Agents {
            self.refresh_agents();
        }
        if matches!(page, Page::General | Page::Privacy | Page::Devices) {
            self.recheck();
        }
    }
    pub fn go(&mut self, page: Page) {
        if self.desktop.page != page {
            self.desktop.previous.push(self.desktop.page);
            self.desktop.next.clear();
            self.select_page(page);
        }
    }
    pub fn back(&mut self) {
        if self.desktop.prefs.step < 6 {
            self.step(self.desktop.prefs.step.saturating_sub(1));
            return;
        }
        if let Some(p) = self.desktop.previous.pop() {
            self.desktop.next.push(self.desktop.page);
            self.select_page(p);
        }
    }
    fn forward(&mut self) {
        if let Some(p) = self.desktop.next.pop() {
            self.desktop.previous.push(self.desktop.page);
            self.select_page(p);
        }
    }
    fn navigation(&self, cx: &Context<Self>) -> impl IntoElement {
        let t = self.palette;
        let mut list = div().id("navigation").overflow_y_scroll().flex_1().px_2();
        for page in Page::ALL {
            let selected = page == self.desktop.page;
            list = list.child(
                div()
                    .id(page.label())
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .h(px(35.))
                    .rounded(px(9.))
                    .cursor_pointer()
                    .tab_index(0)
                    .when(matches!(page, Page::Music | Page::General), |v| v.mt_3())
                    .when(selected, |v| {
                        v.bg(rgb(t.selected)).font_weight(FontWeight::SEMIBOLD)
                    })
                    .hover(move |v| v.bg(rgb(t.hover)))
                    .focus_visible(move |v| v.border_1().border_color(rgb(t.accent)))
                    .on_click(cx.listener(move |p, _, _, cx| {
                        p.go(page);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(20.))
                            .text_center()
                            .text_size(px(17.))
                            .text_color(rgb(t.muted))
                            .child(page.icon()),
                    )
                    .child(div().truncate().text_size(px(13.)).child(tr(page.label()))),
            );
        }
        div()
            .w(px(192.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(t.rail))
            .border_r_1()
            .border_color(rgb(t.line))
            .child(
                div()
                    .h(px(51.))
                    .window_control_area(gpui::WindowControlArea::Drag),
            )
            .child(list)
            .child(
                div()
                    .p_4()
                    .text_size(px(12.))
                    .text_color(rgb(t.muted))
                    .child(format!("DeskCat  {}", env!("CARGO_PKG_VERSION"))),
            )
    }
    pub fn device_list(&self, cx: &Context<Self>) -> gpui::Div {
        let mut list = div().flex().flex_col().gap_2().child(section("내 기기"));
        if self.devices.saved.is_empty() {
            list = list.child(self.palette.sub("저장된 기기가 없습니다."));
        }
        for (&id, name) in &self.devices.saved {
            list =
                list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().child(self.row(id, name, false, cx)))
                        .child(div().id(SharedString::from(format!("remove-{id}"))).child(
                            self.button(cx, "목록에서 삭제", false, move |p| p.forget(id)),
                        )),
                );
        }
        list = list.child(section("주변 기기"));
        let mut found = false;
        for (&id, name) in &self.devices.nearby {
            if !self.devices.saved.contains_key(&id) {
                list = list.child(self.row(id, name, true, cx));
                found = true;
            }
        }
        if !found {
            list = list.child(self.palette.sub(if self.busy.is_some() {
                "찾는 중…"
            } else {
                "새 기기가 없습니다."
            }));
        }
        list.child(
            self.button(cx, self.busy.unwrap_or("기기 다시 찾기"), true, |p| {
                p.send(Op::Scan)
            }),
        )
    }
    pub fn screen(&mut self, w: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        let page = self.desktop.page;
        let t = self.palette;
        let setup = self.desktop.prefs.step < 6;
        let body = if setup {
            self.onboarding(cx).into_any_element()
        } else {
            match page {
                Page::Devices => self.device_list(cx).into_any_element(),
                Page::Eyes | Page::Motions | Page::Home => {
                    if let Some((id, s)) = self.devices.connection {
                        if page == Page::Eyes {
                            self.controls(id, s, w, cx).into_any_element()
                        } else {
                            self.home(id, s, w, cx).into_any_element()
                        }
                    } else {
                        self.disconnected_view(cx).into_any_element()
                    }
                }
                _ => self.settings_view(cx).into_any_element(),
            }
        };
        let mut toolbar = div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(52.))
            .flex_none()
            .px_5()
            .window_control_area(gpui::WindowControlArea::Drag);
        if !setup {
            if self.collapsed {
                toolbar = toolbar.pl(px(84.));
            }
            toolbar = toolbar
                .child(self.button(cx, "◫", false, |p| p.collapsed = !p.collapsed))
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .child(self.button(cx, "‹", false, Self::back))
                        .child(self.button(cx, "›", false, Self::forward)),
                )
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .font_weight(FontWeight::BOLD)
                        .child(tr(page.label())),
                )
                .when_some(self.integrations.battery, |v, mv| {
                    v.child(t.sub(&integrations::battery_label(mv)))
                })
                .child(self.button(cx, "↻", false, |p| {
                    p.recheck();
                    if p.desktop.page == Page::Agents {
                        p.refresh_agents();
                    } else if p.devices.connection.is_none()
                        && matches!(p.desktop.page, Page::Devices | Page::Home)
                        && p.desktop.auth == Bluetooth::Allowed
                    {
                        p.send(Op::Scan);
                    }
                }));
        } else {
            toolbar = toolbar
                .justify_end()
                .child(t.sub(&format!("{} / 6", self.desktop.prefs.step + 1)));
        }
        div()
            .size_full()
            .flex()
            .when(!setup && !self.collapsed, |v| v.child(self.navigation(cx)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .flex_1()
                    .h_full()
                    .child(toolbar)
                    .child(
                        div()
                            .id((
                                "detail",
                                page as usize * 10 + self.desktop.prefs.step as usize,
                            ))
                            .flex_1()
                            .overflow_y_scroll()
                            .px_5()
                            .py_2()
                            .when(self.desktop.readonly, |v| {
                                v.child(
                                    t.sub("저장된 설정을 읽지 못했습니다. 원본 파일을 확인하세요."),
                                )
                            })
                            .when_some(self.error.as_ref(), |v, e| {
                                v.child(
                                    div()
                                        .text_color(rgb(t.error))
                                        .mb_2()
                                        .child(locale::error(e)),
                                )
                            })
                            .when_some(self.desktop.due, |v, _| {
                                v.child(
                                    div()
                                        .flex()
                                        .justify_between()
                                        .child(tr("다시 연결 시도 중"))
                                        .child(self.button(cx, "취소", false, |p| {
                                            p.desktop.cancel_retry()
                                        })),
                                )
                            })
                            .child(body),
                    ),
            )
    }
}
