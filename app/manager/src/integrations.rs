use super::*;
use deskcat_core::{Agent, battery_percent};
use std::{
    process::Command as Process,
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn music_keeps_sending_during_agent_work() {
        let (tx, rx) = async_channel::bounded(8);
        let mut p = Panel::new(tx, None);
        let id = Uuid::from_u128(9);
        p.devices.connection = Some((id, Settings::default()));
        p.receive(Event::Equalizer(id));
        p.receive(Event::Reactions(id));
        p.integrations.music = true;
        p.coding_event("claude start", Duration::ZERO);
        rx.try_recv().unwrap();
        p.send_music(id, 62, 41, [15, 0, 1, 6, 10, 0, 5]);
        assert!(matches!(rx.try_recv(),Ok(Op::Send(_,s)) if s=="eq f016a05"));
        p.coding_event("done", Duration::from_secs(2));
        assert!(rx.is_empty());
    }
    #[test]
    fn reaction_capability_does_not_require_battery_notifications() {
        let (tx, rx) = async_channel::bounded(8);
        let mut p = Panel::new(tx, None);
        let id = Uuid::from_u128(7);
        p.devices.connection = Some((id, Settings::default()));
        p.receive(Event::Reactions(id));
        p.coding_event("codex start", Duration::ZERO);
        assert!(p.integrations.battery.is_none());
        assert!(matches!(rx.try_recv(),Ok(Op::Send(_,s)) if s=="agent codex start"));
        p.receive(Event::Disconnected);
        assert!(!p.integrations.supported);
    }
    #[test]
    fn completion_during_scan_stops_work_heartbeat() {
        let (tx, rx) = async_channel::bounded(8);
        let mut p = Panel::new(tx, None);
        let id = Uuid::from_u128(12);
        p.devices.connection = Some((id, Settings::default()));
        p.receive(Event::Battery(id, 3900));
        p.coding_event("opencode start", Duration::ZERO);
        assert!(p.integrations.work.is_some());
        p.busy = Some("검색 중…");
        p.coding_event("opencode done", Duration::from_secs(1));
        assert!(p.integrations.work.is_none());
        assert_eq!(rx.len(), 1);
        p.busy = None;
        rx.try_recv().unwrap();
        p.sync_mac();
        assert!(matches!(rx.try_recv(),Ok(Op::Send(_,s)) if s=="agent opencode done"));
    }
    #[test]
    fn lock_transition_is_sent_once_and_unlock_is_not_wake() {
        let (tx, rx) = async_channel::bounded(8);
        let mut p = Panel::new(tx, None);
        let id = Uuid::from_u128(5);
        p.devices.connection = Some((id, Settings::default()));
        p.integrations.lock_sync = true;
        p.integrations.locked = true;
        p.receive(Event::Battery(id, 3900));
        p.sync_mac();
        p.integrations.locked = false;
        p.sync_mac();
        for expected in ["lock", "unlock"] {
            assert!(matches!(rx.try_recv(),Ok(Op::Send(_,s)) if s==expected));
        }
        assert!(rx.is_empty());
    }
}

pub fn battery_label(mv: u16) -> String {
    match battery_percent(mv) {
        Some(n) => format!("≈ {n}% · {:.2} V", mv as f32 / 1000.),
        None => tr("배터리 미확인"),
    }
}

pub struct Integration {
    pub enabled: bool,
    pub last: Option<Instant>,
    pub reactions: coding::Reactions,
    pub(super) state: String,
    pub(super) detected: bool,
}
impl Default for Integration {
    fn default() -> Self {
        Self {
            enabled: true,
            last: None,
            reactions: Default::default(),
            state: "checking".into(),
            detected: false,
        }
    }
}

type Report = (Agent, bool, Result<String, String>);
pub struct Integrations {
    pub agents: [Integration; 3],
    pub battery: Option<u16>,
    pub supported: bool,
    pub equalizer: bool,
    pub(super) capture: Option<audio::Capture>,
    pub(super) music: bool,
    pub(super) lock_sync: bool,
    pub(super) locked: bool,
    pub sent_lock: bool,
    pub(super) sensitivity: u32,
    pub(super) strength: u32,
    pub(super) level: u8,
    pub(super) work: Option<(Agent, Instant, Instant)>,
    pub deferred: Option<(Agent, String, Instant)>,
    reports: Option<async_channel::Sender<Report>>,
    pub(super) pending: bool,
    pub(super) message: Option<String>,
    pub(super) audio_error: Option<String>,
}
impl Default for Integrations {
    fn default() -> Self {
        Self {
            agents: Default::default(),
            battery: None,
            supported: false,
            equalizer: false,
            capture: None,
            music: false,
            lock_sync: false,
            locked: false,
            sent_lock: false,
            sensitivity: 60,
            strength: 80,
            level: 0,
            work: None,
            deferred: None,
            reports: None,
            pending: false,
            message: None,
            audio_error: None,
        }
    }
}

impl Integrations {
    pub fn music_active(&self) -> bool {
        self.music && self.level > 0
    }
    #[cfg(test)]
    pub fn example(&mut self) {
        self.supported = true;
        for (r, state) in self
            .agents
            .iter_mut()
            .zip(["installed", "repair", "missing"])
        {
            r.state = state.into();
            r.detected = true;
        }
    }
    pub fn reset_link(&mut self) {
        self.capture = None;
        self.level = 0;
        self.battery = None;
        self.supported = false;
        self.equalizer = false;
        self.sent_lock = false;
        self.work = None;
        self.deferred = None;
        for agent in &mut self.agents {
            agent.reactions = Default::default();
        }
    }
    pub fn work(&mut self, a: Agent, signal: &str) {
        self.deferred = None;
        let now = Instant::now();
        if matches!(signal, "start" | "tool") {
            self.work = Some((a, now, now));
        } else if self.work.is_some_and(|w| w.0 == a) {
            self.work = None;
        }
    }
    pub(super) fn prefs(&self) -> [u32; 7] {
        [
            self.music as u32,
            self.lock_sync as u32,
            self.sensitivity,
            self.strength,
            self.agents[0].enabled as u32,
            self.agents[1].enabled as u32,
            self.agents[2].enabled as u32,
        ]
    }
    pub(super) fn restore(&mut self, values: [u32; 7]) {
        let [music, lock, sensitivity, strength, a, b, c] = &values;
        {
            self.music = *music == 1;
            self.lock_sync = *lock == 1;
            self.sensitivity = (*sensitivity).clamp(10, 100);
            self.strength = (*strength).clamp(10, 100);
            for (row, on) in self.agents.iter_mut().zip([a, b, c]) {
                row.enabled = *on == 1;
            }
        }
    }
}

fn installer(agent: Agent, action: &str) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut path = exe.parent().unwrap().join("../Resources/hooks/install.py");
    if !path.exists() && cfg!(debug_assertions) {
        path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hooks/install.py");
    }
    if !path.is_file() {
        return Err("앱의 연동 설치 파일을 찾지 못했습니다.".into());
    }
    let mut command = Process::new("/usr/bin/python3");
    command.arg("-I").arg(path).args(["--agent", agent.id()]);
    if !action.is_empty() {
        command.arg(action);
    }
    let result = command.output().map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err(String::from_utf8_lossy(&result.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&result.stdout).trim().to_owned())
}

fn detected(a: Agent) -> bool {
    let mut dirs = vec![
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        for d in [".local/bin", ".opencode/bin", ".bun/bin", ".cargo/bin"] {
            dirs.push(PathBuf::from(&home).join(d));
        }
    }
    dirs.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    dirs.iter().any(|d| d.join(a.id()).is_file())
}

impl Panel {
    pub(super) fn manage_agent(&mut self, agent: Agent, action: &'static str) {
        let Some(tx) = self.integrations.reports.clone() else {
            return;
        };
        if self.integrations.pending {
            return;
        }
        self.integrations.pending = true;
        self.integrations.message = None;
        std::thread::spawn(move || {
            let status = installer(agent, action).and_then(|_| installer(agent, "--status"));
            let _ = tx.send_blocking((agent, detected(agent), status));
        });
    }
    pub fn refresh_agents(&mut self) {
        let Some(tx) = self.integrations.reports.clone() else {
            return;
        };
        if self.integrations.pending {
            return;
        }
        self.integrations.pending = true;
        self.integrations.message = None;
        std::thread::spawn(move || {
            for a in Agent::ALL {
                let _ = tx.send_blocking((a, detected(a), installer(a, "--status")));
            }
        });
        for row in &mut self.integrations.agents {
            row.state = "checking".into();
        }
    }
    pub fn start_integrations(&mut self, cx: &mut Context<Self>) {
        audio::watch_lock();
        self.integrations.locked = audio::locked();
        let (tx, rx) = async_channel::unbounded();
        self.integrations.reports = Some(tx);
        cx.spawn(async move |this, cx| {
            while let Ok((a, detected, status)) = rx.recv().await {
                if this
                    .update(cx, |p, cx| {
                        let i = &mut p.integrations;
                        let row = &mut i.agents[a as usize];
                        row.detected = detected;
                        row.state = status.unwrap_or_else(|e| {
                            i.message = Some(e);
                            "error".into()
                        });
                        if row.state == "missing" && i.work.is_some_and(|w| w.0 == a) {
                            i.work = None;
                            if let Some((id, _)) = p.devices.connection
                                && i.supported
                            {
                                let _ = p
                                    .sender
                                    .try_send(Op::Send(id, format!("agent {} stop", a.id())));
                            }
                        }
                        i.pending = i.agents.iter().any(|r| r.state == "checking");
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let mut interval = 500;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(interval))
                    .await;
                let Ok(fast) = this.update(cx, |p, cx| {
                    p.integrations.locked = audio::locked();
                    p.desktop_tick(cx);
                    p.sync_mac();
                    if p.visible_updates() {
                        cx.notify();
                    }
                    p.integrations.capture.is_some()
                        || (p.desktop.active
                            && p.devices.connection.is_some()
                            && matches!(p.desktop.page, Page::Home | Page::Motions))
                }) else {
                    break;
                };
                interval = if fast { 80 } else { 500 };
            }
        })
        .detach();
        self.refresh_agents();
    }
    pub fn sync_mac(&mut self) {
        let Some((id, s)) = self.devices.connection else {
            return;
        };
        let i = &mut self.integrations;
        if !i.supported {
            return;
        }
        let lock = i.lock_sync && i.locked;
        if lock != i.sent_lock
            && self
                .sender
                .try_send(Op::Send(id, if lock { "lock" } else { "unlock" }.into()))
                .is_ok()
        {
            i.sent_lock = lock;
        }
        if !i.music || s.asleep || i.locked || self.desktop.prefs.step < 3 {
            i.capture = None;
            i.level = 0;
            self.desktop.bands = [0; 7];
        } else if i.capture.is_none() && (self.desktop.active || self.desktop.audio_verified) {
            match audio::Capture::start() {
                Ok(stream) => i.capture = Some(stream),
                Err(msg) => {
                    i.music = false;
                    i.audio_error = Some(msg);
                    self.save_preferences();
                    return;
                }
            }
        }
        if lock || s.asleep || self.busy.is_some() || self.drag.is_some() || !self.sender.is_empty()
        {
            return;
        }
        if let Some((a, cmd, time)) = i.deferred.take()
            && time.elapsed().as_secs() < 6
            && i.agents[a as usize].enabled
        {
            let _ = self.sender.try_send(Op::Send(id, cmd));
            return;
        }
        if let Some((agent, started, updated)) = i.work {
            if started.elapsed().as_secs() >= 300 || !i.agents[agent as usize].enabled {
                i.work = None;
                let _ = self
                    .sender
                    .try_send(Op::Send(id, format!("agent {} stop", agent.id())));
            } else if updated.elapsed().as_secs() >= 10 {
                i.work = Some((agent, started, Instant::now()));
                let _ = self
                    .sender
                    .try_send(Op::Send(id, format!("agent {} start", agent.id())));
            }
        }
        if let Some(c) = &mut i.capture {
            if c.stalled() {
                i.audio_error = Some(
                    "오디오 입력이 없습니다. 시스템 오디오 녹음 권한을 확인하고 다시 켜세요."
                        .into(),
                );
                i.music = false;
                i.capture = None;
                i.level = 0;
                self.save_preferences();
                return;
            }
            if c.received {
                self.desktop.audio_verified = true;
            }
            let (vol, kick, bands) = c.levels(i.sensitivity, i.strength);
            self.send_music(id, vol, kick, bands);
        }
    }
    fn send_music(&mut self, id: Uuid, vol: u8, kick: u8, bands: [u8; 7]) {
        let i = &mut self.integrations;
        i.level = vol.max(kick);
        self.desktop.bands = bands;
        if i.level > 0
            && (self.desktop.prefs.music_first
                || (i.work.is_none() && std::time::Instant::now() >= self.desktop.agent_until))
        {
            let now = self.desktop.started.elapsed().as_millis() as u64;
            let cmd = if i.equalizer && !self.desktop.prefs.rhythm {
                self.preview_cat.spectrum(bands, now);
                let mut text = String::from("eq ");
                text.extend(bands.map(|v| char::from_digit(v.into(), 16).unwrap()));
                text
            } else {
                self.preview_cat.beat(vol, kick, now);
                format!("beat {vol} {kick}")
            };
            let _ = self.sender.try_send(Op::Send(id, cmd));
        }
    }
    pub(super) fn switch(
        &self,
        cx: &Context<Self>,
        id: &'static str,
        on: bool,
        action: impl Fn(&mut Self) + 'static,
    ) -> impl IntoElement {
        let palette = self.palette;
        div()
            .id(id)
            .h(px(32.))
            .flex()
            .items_center()
            .gap_2()
            .flex_none()
            .cursor_pointer()
            .tab_index(0)
            .rounded_md()
            .focus_visible(|v| v.border_2().border_color(rgb(palette.accent)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .w(px(42.))
                    .h(px(21.))
                    .p(px(2.))
                    .rounded_full()
                    .bg(rgb(if on { 0xffc400 } else { palette.track }))
                    .when(on, |v| v.justify_end())
                    .child(
                        div()
                            .w(px(22.))
                            .h(px(17.))
                            .rounded_full()
                            .bg(rgb(0xffffff))
                            .shadow_sm(),
                    ),
            )
            .on_click(cx.listener(move |panel, _, _, cx| {
                action(panel);
                cx.notify();
            }))
    }
}
