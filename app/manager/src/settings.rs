use super::*;
use deskcat_core::Agent;
use permissions::{Bluetooth, Login};
use std::{cell::Cell, rc::Rc};

pub const SIGNALS: [(&str, &str); 6] = [
    ("start", "작업 시작"),
    ("tool", "도구 실행"),
    ("ask", "승인 요청"),
    ("done", "작업 완료"),
    ("error", "도구 오류"),
    ("failed", "작업 실패"),
];
const NAMES: [&str; 3] = ["Claude Code", "OpenCode", "Codex"];
fn stack() -> gpui::Div {
    div().flex().flex_col().gap_3().pb_4()
}
fn row() -> gpui::Div {
    div().flex().items_center().flex_wrap().gap_2()
}
fn heading(s: &str) -> gpui::Div {
    div()
        .text_size(px(20.))
        .font_weight(FontWeight::BOLD)
        .child(tr(s))
}
impl Panel {
    fn group(&self) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .px_3()
            .py_1()
            .rounded(px(13.))
            .bg(rgb(if self.palette.surface == theme::LIGHT.surface {
                0xffffff
            } else {
                0x262627
            }))
    }
    fn line(&self, label: &str) -> gpui::Div {
        row()
            .min_h(px(44.))
            .py_1()
            .border_b_1()
            .border_color(rgb(self.palette.line))
            .child(div().flex_1().child(tr(label)))
    }
    fn option(
        &self,
        cx: &Context<Self>,
        key: &'static str,
        on: bool,
        f: impl Fn(&mut Self) + 'static,
    ) -> gpui::Div {
        self.line(key).child(self.switch(cx, key, on, move |p| {
            f(p);
            p.save_preferences();
            p.sync_mac();
        }))
    }
    fn language_choices(&self, cx: &Context<Self>) -> gpui::Div {
        let mut choices = row();
        for (code, label) in [
            ("system", "시스템 기본값"),
            ("ko", "한국어"),
            ("en", "English"),
            ("ja", "日本語"),
            ("zh-Hans", "简体中文"),
            ("zh-Hant", "繁體中文"),
        ] {
            let t = self.palette;
            let selected = self.desktop.prefs.language == code;
            choices = choices.child(
                div()
                    .id(code)
                    .px_2()
                    .py_2()
                    .rounded_md()
                    .tab_index(0)
                    .cursor_pointer()
                    .bg(rgb(if selected { t.accent } else { t.button }))
                    .text_color(rgb(if selected { 0x201900 } else { t.ink }))
                    .text_size(px(13.))
                    .focus_visible(move |v| v.border_2().border_color(rgb(t.muted)))
                    .on_click(cx.listener(move |p, _, _, cx| {
                        p.desktop.prefs.language = code.into();
                        p.change_language(cx);
                        p.save_preferences();
                        cx.notify();
                    }))
                    .child(tr(label)),
            );
        }
        choices
    }
    fn bluetooth_view(&self, cx: &Context<Self>) -> gpui::Div {
        let d = &self.desktop;
        let intro = match d.auth {
            Bluetooth::Denied => "시스템 설정에서 DeskCat의 Bluetooth 접근을 허용하세요.",
            Bluetooth::Restricted => "이 Mac에서는 관리자가 Bluetooth 접근을 제한했습니다.",
            Bluetooth::Allowed if d.power == Some(false) => "Bluetooth를 켠 뒤 다시 확인하세요.",
            _ => "기기를 찾고 눈을 제어하려면 Bluetooth 접근이 필요합니다.",
        };
        let mut buttons = row();
        if matches!(d.auth, Bluetooth::Allowed | Bluetooth::Unknown) {
            buttons = buttons.child(self.button(
                cx,
                self.busy.unwrap_or(if d.auth == Bluetooth::Allowed {
                    "기기 찾기"
                } else {
                    "Bluetooth 허용 및 검색"
                }),
                true,
                |p| p.send(Op::Scan),
            ));
        }
        if matches!(d.auth, Bluetooth::Denied | Bluetooth::Restricted) || d.power == Some(false) {
            buttons = buttons.child(self.button(cx, "시스템 설정 열기", false, |_| {
                permissions::open_bluetooth()
            }));
        }
        buttons = buttons.child(self.button(cx, "다시 확인", false, |p| p.recheck()));
        self.group()
            .child(
                self.line("Bluetooth")
                    .child(self.palette.sub(d.bluetooth_label())),
            )
            .child(div().py_2().child(self.palette.sub(intro)))
            .child(buttons.pb_2())
    }
    fn login_option(&self, cx: &Context<Self>) -> gpui::Div {
        match self.desktop.login {
            Login::Unsupported => self
                .line("로그인 시 자동 실행")
                .child(self.palette.sub("지원되지 않음")),
            Login::Pending => self.line("시스템 승인 대기 중").child(self.button(
                cx,
                "시스템 설정 열기",
                false,
                |_| permissions::open_login(),
            )),
            state => self.option(
                cx,
                "로그인 시 자동 실행",
                state == Login::On,
                move |p| {
                    if let Err(e) = permissions::set_login(state != Login::On) {
                        p.error = Some(e);
                    }
                    p.recheck();
                },
            ),
        }
    }
    pub fn onboarding(&self, cx: &Context<Self>) -> gpui::Div {
        let step = self.desktop.prefs.step;
        let mut body = stack()
            .pt_2()
            .px_5()
            .child(row().children((0..6).map(|n| {
                div()
                    .h(px(4.))
                    .flex_1()
                    .rounded_full()
                    .bg(rgb(if n <= step {
                        self.palette.accent
                    } else {
                        self.palette.track
                    }))
            })))
            .child(heading(
                [
                    "DeskCat에 오신 것을 환영합니다",
                    "권한 확인",
                    "연결할 기기를 선택하세요",
                    "음악 반응",
                    "에이전트",
                    "설정 확인",
                ][step as usize],
            ));
        body = match step {
            0 => body
                .child(self.cat_banner())
                .child(
                    self.palette
                        .sub("사용할 언어를 선택하세요. 설정에서 언제든 바꿀 수 있습니다."),
                )
                .child(self.language_choices(cx)),
            1 => body.child(self.bluetooth_view(cx)),
            2 => body
                .child(
                    self.palette
                        .sub("USB 전원을 연결하고 DeskCat을 가까이 두세요."),
                )
                .child(self.device_list(cx)),
            3 => body
                .child(
                    self.palette
                        .sub("음악을 켜면 macOS에서 시스템 오디오 녹음 권한을 요청할 수 있습니다."),
                )
                .child(self.music_view(cx)),
            4 => body.child(self.agents_view(cx)),
            _ => body
                .child(
                    self.group()
                        .child(
                            self.line("Bluetooth")
                                .child(tr(self.desktop.bluetooth_label())),
                        )
                        .child(self.line("기기").child(self.connected_name()))
                        .child(self.line("음악 반응").child(tr(if self.integrations.music {
                            "켜짐"
                        } else {
                            "꺼짐"
                        })))
                        .child(self.login_option(cx)),
                )
                .child(self.palette.sub("기기 없이 계속할 수 있습니다.")),
        };
        body.child(
            row()
                .justify_between()
                .when(step > 0, |v| {
                    v.child(self.button(cx, "이전", false, Self::back))
                })
                .child(self.button(
                    cx,
                    match step {
                        0 => "시작하기",
                        1 | 2 if self.devices.connection.is_none() => "나중에 연결",
                        5 => "완료",
                        _ => "다음",
                    },
                    true,
                    move |p| {
                        p.step(if step == 1 && p.devices.connection.is_none() {
                            3
                        } else {
                            step + 1
                        })
                    },
                )),
        )
    }
    fn connected_name(&self) -> String {
        self.devices
            .connection
            .and_then(|(id, _)| self.devices.saved.get(&id).cloned())
            .unwrap_or_else(|| tr("연결 안 됨"))
    }
    fn cat_banner(&self) -> gpui::Div {
        div()
            .flex()
            .justify_center()
            .items_center()
            .rounded(px(18.))
            .bg(rgb(0x0c0c0e))
            .h(px(144.))
            .gap(px(42.))
            .children((0..2).map(|_| div().rounded_full().bg(rgb(0xffc400)).w(px(26.)).h(px(50.))))
    }
    pub fn disconnected_view(&self, cx: &Context<Self>) -> gpui::Div {
        stack()
            .child(self.cat_banner())
            .child(heading(self.busy.unwrap_or("기기를 선택하세요")))
            .child(self.palette.sub("기기를 연결하면 사용할 수 있습니다."))
            .when(
                self.desktop.auth != Bluetooth::Allowed || self.desktop.power == Some(false),
                |v| v.child(self.bluetooth_view(cx)),
            )
            .when(self.desktop.auth == Bluetooth::Allowed, |v| {
                v.child(self.device_list(cx))
            })
    }
    pub fn home(
        &mut self,
        id: Uuid,
        s: Settings,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let image = self.preview(s, w, cx);
        let mut main = stack()
            .child(
                div()
                    .bg(rgb(0))
                    .rounded(px(18.))
                    .flex()
                    .justify_center()
                    .h(px(198.))
                    .child(img(image).w(px(231.)).h(px(198.))),
            )
            .child(
                row()
                    .child(heading(&self.connected_name()))
                    .child(
                        self.palette
                            .sub(if s.asleep { "수면 중" } else { "연결됨" }),
                    )
                    .child(div().flex_1())
                    .child(self.button(
                        cx,
                        if s.asleep { "깨우기" } else { "재우기" },
                        true,
                        move |p| {
                            p.send(Op::Send(id, if s.asleep { "wake" } else { "sleep" }.into()))
                        },
                    ))
                    .child(self.button(cx, "연결 해제", false, |p| p.send(Op::Disconnect))),
            );
        if self.desktop.page == Page::Motions {
            if s.asleep {
                return main.child(self.palette.sub("깨우기를 누르면 다시 움직입니다."));
            }
            let mut grid = row();
            for (cmd, label) in [
                ("happy", "웃기"),
                ("wink", "윙크"),
                ("surprise", "놀라기"),
                ("idle", "기본"),
            ]
            .into_iter()
            .chain(
                deskcat_core::Gesture::ALL
                    .into_iter()
                    .filter(|_| self.integrations.supported)
                    .map(|g| (g.name(), g.label())),
            ) {
                grid = grid.child(self.button(cx, label, self.face == cmd, move |p| {
                    p.send(Op::Send(id, cmd.into()))
                }));
            }
            return main.child(section("표정")).child(grid);
        }
        let mut links = self.group();
        for pg in [Page::Eyes, Page::Motions, Page::Music, Page::Agents] {
            links = links.child(
                self.line(pg.label())
                    .id(pg.label())
                    .cursor_pointer()
                    .tab_index(0)
                    .when(pg == Page::Music, |v| {
                        v.child(self.palette.sub(self.audio_status()))
                    })
                    .child(self.palette.sub("›"))
                    .on_click(cx.listener(move |p, _, _, cx| {
                        p.go(pg);
                        cx.notify();
                    })),
            );
        }
        links = links.child(self.option(
            cx,
            "Mac 잠금 시 수면",
            self.integrations.lock_sync,
            |p| p.integrations.lock_sync = !p.integrations.lock_sync,
        ));
        main = main.child(links).child(section("최근 활동"));
        if self.desktop.recent.is_empty() {
            main = main.child(
                self.palette
                    .sub("기기와 연동에서 발생한 최근 활동이 여기에 표시됩니다."),
            );
        }
        for (label, when) in self.desktop.recent.iter().take(6) {
            main = main.child(
                row()
                    .justify_between()
                    .child(tr(label))
                    .child(self.palette.sub(&format!(
                        "{} {}",
                        when.elapsed().as_secs(),
                        tr("초 전")
                    ))),
            );
        }
        main
    }
    pub fn preset_row(&self, id: Uuid, s: Settings, cx: &Context<Self>) -> gpui::Div {
        let saved = self
            .desktop
            .prefs
            .presets
            .get(&id.to_string())
            .and_then(|v| Settings::decode(v));
        row()
            .child(section("눈 프리셋"))
            .child(self.button(cx, "현재 설정 저장", false, move |p| {
                p.desktop.prefs.presets.insert(id.to_string(), s.bytes());
                p.save_preferences();
                p.desktop.notice = Some(tr("저장됨"));
            }))
            .when_some(saved, |v, old| {
                v.child(self.button(cx, "불러오기", true, move |p| {
                    if s.personal.is_none() && old.eyes as u8 >= 5 {
                        return;
                    }
                    for cmd in [
                        format!("eyes {}", old.eyes.name()),
                        format!("offset {}", old.offset),
                        format!("light {}", old.light),
                    ] {
                        p.send(Op::Send(id, cmd));
                    }
                    if s.color.is_some() {
                        p.send_color(id, old.color.unwrap(), true);
                    }
                    if s.personal.is_some() {
                        p.send(Op::Send(id, format!("size {}", old.personal.unwrap().size)));
                    }
                }))
            })
            .when_some(self.desktop.notice.as_ref(), |v, n| v.child(n.clone()))
    }
    fn level_control(&self, cx: &Context<Self>, sensitivity: bool) -> gpui::Div {
        let value = if sensitivity {
            self.integrations.sensitivity
        } else {
            self.integrations.strength
        };
        let label = if sensitivity {
            "감도"
        } else {
            "반응 강도"
        };
        let ratio = gpui::relative((value - 10) as f32 / 90.);
        let b = Rc::new(Cell::new(Bounds::<gpui::Pixels>::default()));
        let capture = b.clone();
        row()
            .child(div().w(px(112.)).child(tr(label)))
            .child(
                div()
                    .on_children_prepainted(move |c, _, _| capture.set(c[0]))
                    .id(label)
                    .flex_1()
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .px_2()
                    .cursor_pointer()
                    .tab_index(0)
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |p, e: &gpui::MouseDownEvent, _, cx| {
                            let b = b.get();
                            p.desktop.volume_drag =
                                Some((sensitivity, b.origin.x.into(), b.size.width.into()));
                            p.move_level(e.position.x, false);
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(move |p, e: &gpui::KeyDownEvent, _, cx| {
                        let target = if sensitivity {
                            &mut p.integrations.sensitivity
                        } else {
                            &mut p.integrations.strength
                        };
                        match e.keystroke.key.as_str() {
                            "left" | "down" => *target = target.saturating_sub(5).max(10),
                            "right" | "up" => *target = (*target + 5).min(100),
                            _ => return,
                        }
                        p.save_preferences();
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w_full()
                            .relative()
                            .h(px(5.))
                            .rounded_full()
                            .bg(rgb(self.palette.track))
                            .child(
                                div()
                                    .h_full()
                                    .w(ratio)
                                    .rounded_full()
                                    .bg(rgb(self.palette.accent)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(ratio)
                                    .ml(px(-8.))
                                    .top(px(-6.))
                                    .size(px(17.))
                                    .rounded_full()
                                    .shadow_sm()
                                    .border_1()
                                    .border_color(rgb(self.palette.line))
                                    .bg(rgb(0xffffff)),
                            ),
                    ),
            )
            .child(div().w(px(42.)).text_right().child(format!("{value}%")))
    }
    pub fn move_level(&mut self, x: gpui::Pixels, end: bool) {
        if let Some((sens, left, width)) = self.desktop.volume_drag {
            let v =
                10 + (((f32::from(x) - left) / width.max(1.)).clamp(0., 1.) * 90.).round() as u32;
            if sens {
                self.integrations.sensitivity = v;
            } else {
                self.integrations.strength = v;
            }
            if end {
                self.desktop.volume_drag = None;
                self.save_preferences();
            }
        }
    }
    fn audio_status(&self) -> &'static str {
        let i = &self.integrations;
        if !i.music {
            if i.audio_error.is_some() {
                "입력 미확인"
            } else {
                "꺼짐"
            }
        } else if self.devices.connection.is_none() {
            "기기 연결 대기"
        } else if !i.supported {
            "지원되지 않음"
        } else if i.locked || self.devices.connection.is_some_and(|(_, s)| s.asleep) {
            "일시 정지"
        } else if !i.capture.as_ref().is_some_and(|c| c.received) {
            "입력 확인 중"
        } else if i.level == 0 {
            "무음"
        } else {
            "입력 확인됨"
        }
    }
    fn music_view(&self, cx: &Context<Self>) -> gpui::Div {
        let i = &self.integrations;
        stack()
            .child(
                self.group()
                    .child(self.option(cx, "음악 반응", i.music, |p| {
                        p.integrations.music = !p.integrations.music;
                        p.integrations.audio_error = None;
                    }))
                    .child(
                        self.line(self.audio_status())
                            .child(format!("{}%", i.level)),
                    )
                    .child(
                        row()
                            .justify_center()
                            .h(px(78.))
                            .children(self.desktop.bands.map(|v| {
                                div()
                                    .w(px(12.))
                                    .h(px(6. + v as f32 * 4.))
                                    .rounded_full()
                                    .bg(rgb(if i.capture.is_some() {
                                        self.palette.accent
                                    } else {
                                        self.palette.track
                                    }))
                            })),
                    ),
            )
            .child(self.palette.sub(
                "알림과 통화를 포함한 Mac의 모든 소리에 반응합니다. 오디오는 저장하지 않습니다.",
            ))
            .when_some(i.audio_error.as_ref(), |v, m| {
                v.child(locale::error(m)).child(self.button(
                    cx,
                    "시스템 설정 열기",
                    false,
                    |_| permissions::open_audio(),
                ))
            })
            .child(
                self.group()
                    .child(self.level_control(cx, true))
                    .child(self.level_control(cx, false)),
            )
            .child(
                self.group()
                    .child(
                        self.line("반응 모드")
                            .child(self.button(
                                cx,
                                "이퀄라이저",
                                !self.desktop.prefs.rhythm,
                                |p| {
                                    p.desktop.prefs.rhythm = false;
                                    p.save_preferences();
                                },
                            ))
                            .child(self.button(
                                cx,
                                "리듬 모션",
                                self.desktop.prefs.rhythm,
                                |p| {
                                    p.desktop.prefs.rhythm = true;
                                    p.save_preferences();
                                },
                            )),
                    )
                    .child(
                        self.option(cx, "음악 우선", self.desktop.prefs.music_first, |p| {
                            p.desktop.prefs.music_first = !p.desktop.prefs.music_first
                        }),
                    ),
            )
            .child(
                self.palette
                    .sub("음악을 우선하면 작업 중에도 소리에 반응합니다."),
            )
    }
    fn agents_view(&self, cx: &Context<Self>) -> gpui::Div {
        let i = &self.integrations;
        let t = self.palette;
        let selected = self.desktop.agent;
        let mut tiles = row().justify_center().py_2();
        let mut rows = self.group();
        for (idx, a) in Agent::ALL.into_iter().enumerate() {
            let name = NAMES[idx];
            let r = &i.agents[idx];
            let active = idx == selected;
            let [red, green, blue] = a.color();
            let color = u32::from_be_bytes([0, red, green, blue]);
            tiles = tiles.child(
                div()
                    .id(a.id())
                    .tab_index(0)
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .w(px(110.))
                    .on_click(cx.listener(move |p, _, _, cx| {
                        p.desktop.agent = idx;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .size(px(64.))
                            .rounded(px(16.))
                            .border_2()
                            .border_color(rgb(if active { t.accent } else { t.button }))
                            .bg(rgb(t.button))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .w(px(40.))
                                    .h(px(30.))
                                    .rounded(px(12.))
                                    .bg(rgb(color))
                                    .flex()
                                    .justify_center()
                                    .items_center()
                                    .gap_2()
                                    .children((0..2).map(|_| {
                                        div().w(px(4.)).h(px(10.)).rounded_full().bg(rgb(0x282525))
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .px_2()
                            .rounded_full()
                            .text_size(px(12.))
                            .when(active, |v| v.bg(rgb(t.accent)).text_color(rgb(0x201900)))
                            .child(name),
                    ),
            );
            let (state, action) = match r.state.as_str() {
                "installed" => ("설치됨", "제거"),
                "repair" => ("복구 필요", "복구"),
                "missing" => ("미설치", "설치"),
                "error" => ("확인 필요", ""),
                _ => ("확인 중…", ""),
            };
            let status = format!(
                "{} · {}",
                tr(if r.detected {
                    "CLI 감지"
                } else {
                    "CLI 미감지"
                }),
                tr(state)
            );
            rows = rows.child(
                row()
                    .id(name)
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(t.line))
                    .child(div().size(px(12.)).rounded_full().bg(rgb(color)))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(section(name))
                            .child(t.sub(&status)),
                    )
                    .when(!i.pending && !action.is_empty(), |v| {
                        v.child(self.button(cx, action, false, move |p| {
                            p.manage_agent(a, if action == "제거" { "--remove" } else { "" })
                        }))
                    })
                    .when(r.state == "installed", |v| {
                        v.child(self.switch(cx, "agent-switch", r.enabled, move |p| {
                            let r = &mut p.integrations.agents[idx];
                            r.enabled = !r.enabled;
                            p.save_preferences();
                            p.sync_mac();
                        }))
                    })
                    .child(self.button(cx, "›", false, move |p| p.desktop.agent = idx)),
            );
        }
        let mut view=stack().child(self.group().child(tiles)).child(t.sub("선택한 에이전트의 설치와 반응을 관리합니다.")).child(rows)
            .when_some(i.message.as_ref(),|v,m|v.child(locale::error(m))).child(t.sub("설치 후 새 세션을 열어 주세요. Codex는 /hooks에서 DeskCat 명령을 확인하고 신뢰해야 합니다."));
        if self.desktop.prefs.step < 6 {
            return view;
        }
        let a = Agent::ALL[selected];
        let r = &i.agents[selected];
        view = view.child(
            row()
                .child(section(NAMES[selected]))
                .child(
                    t.sub(
                        &r.last
                            .map(|at| format!("{} {}", at.elapsed().as_secs(), tr("초 전")))
                            .unwrap_or_else(|| tr("수신 기록 없음")),
                    ),
                )
                .child(div().flex_1())
                .child(self.button(cx, "표정 테스트", false, move |p| {
                    if let Some((id, _)) = p.devices.connection.filter(|(_, s)| !s.asleep) {
                        p.send(Op::Send(
                            id,
                            if p.integrations.supported {
                                format!("agent {} done", a.id())
                            } else {
                                "happy".into()
                            },
                        ));
                    } else {
                        p.integrations.message = Some("깨어 있는 기기를 연결하세요.".into());
                    }
                })),
        );
        let mut events = self.group();
        for (idx, (_, label)) in SIGNALS.iter().enumerate() {
            if selected == 2 && idx >= 4 {
                continue;
            }
            events = events.child(self.option(
                cx,
                label,
                self.desktop.prefs.events[selected][idx],
                move |p| {
                    let v = &mut p.desktop.prefs.events[selected][idx];
                    *v = !*v;
                },
            ));
        }
        view.child(section("이벤트별 반응")).child(events)
    }
    pub fn settings_view(&self, cx: &Context<Self>) -> gpui::Div {
        let d = &self.desktop;
        let prefs = &d.prefs;
        let i = &self.integrations;
        match d.page {
            Page::Agents => self.agents_view(cx),
            Page::Music => self.music_view(cx),
            Page::General => {
                let mut themes = row();
                for (idx, label) in ["시스템 기본값", "밝게", "어둡게"].into_iter().enumerate()
                {
                    themes =
                        themes.child(self.button(cx, label, self.mode as usize == idx, move |p| {
                            p.mode =
                                [theme::Mode::System, theme::Mode::Light, theme::Mode::Dark][idx];
                            p.save_preferences();
                        }));
                }
                stack()
                    .child(section("언어 및 모양"))
                    .child(
                        self.group()
                            .child(self.line("테마").child(themes))
                            .child(div().py_2().child(self.language_choices(cx))),
                    )
                    .child(section("시작 옵션"))
                    .child(
                        self.group()
                            .child(self.login_option(cx))
                            .child(self.option(
                                cx,
                                "메뉴 막대에 유지",
                                prefs.resident,
                                |p| {
                                    p.desktop.prefs.resident = !p.desktop.prefs.resident;
                                    p.desktop.prefs.hidden &= p.desktop.prefs.resident;
                                },
                            ))
                            .when(prefs.resident, |v| {
                                v.child(self.option(
                                    cx,
                                    "시작할 때 창 숨기기",
                                    prefs.hidden,
                                    |p| p.desktop.prefs.hidden = !p.desktop.prefs.hidden,
                                ))
                            }),
                    )
                    .child(self.palette.sub("다음 실행부터 적용됩니다."))
                    .child(
                        self.group()
                            .child(self.option(
                                cx,
                                "마지막 기기 자동 연결",
                                prefs.connect,
                                |p| p.desktop.prefs.connect = !p.desktop.prefs.connect,
                            ))
                            .child(self.option(
                                cx,
                                "연결이 끊기면 다시 시도",
                                prefs.retry,
                                |p| {
                                    p.desktop.prefs.retry = !p.desktop.prefs.retry;
                                    p.desktop.cancel_retry();
                                },
                            ))
                            .child(self.option(cx, "Mac 잠금 시 수면", i.lock_sync, |p| {
                                p.integrations.lock_sync = !p.integrations.lock_sync
                            })),
                    )
                    .child(self.button(cx, "첫 설정 다시 시작", false, |p| p.step(0)))
            }
            Page::Privacy => {
                let support = if self.devices.connection.is_none() {
                    "연결 필요"
                } else if i.equalizer {
                    "이퀄라이저"
                } else if i.supported {
                    "리듬 모션"
                } else {
                    "기본 제어"
                };
                let report = format!(
                    "DeskCat {}\nBluetooth: {}\nAudio: {}\nBLE: {}\nLocale: {}",
                    env!("CARGO_PKG_VERSION"),
                    tr(d.bluetooth_label()),
                    tr(self.audio_status()),
                    tr(support),
                    locale::current()
                );
                stack()
                    .child(self.bluetooth_view(cx))
                    .child(
                        self.group()
                            .child(
                                self.line("시스템 오디오")
                                    .child(self.palette.sub(self.audio_status()))
                                    .child(self.button(
                                        cx,
                                        "시스템 설정 열기",
                                        false,
                                        |_| permissions::open_audio(),
                                    )),
                            )
                            .child(self.line("연결 상태").child(self.connected_name()))
                            .child(self.line("펌웨어 기능").child(tr(support)))
                            .child(self.line("앱 버전").child(env!("CARGO_PKG_VERSION"))),
                    )
                    .child(
                        self.palette
                            .sub("진단에는 기기 이름과 식별자가 포함되지 않습니다."),
                    )
                    .child(
                        div()
                            .id("copy")
                            .tab_index(0)
                            .cursor_pointer()
                            .p_2()
                            .rounded_md()
                            .bg(rgb(self.palette.button))
                            .child(tr(if d.copied {
                                "복사됨"
                            } else {
                                "진단 복사"
                            }))
                            .on_click(cx.listener(move |p, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    report.clone(),
                                ));
                                p.desktop.copied = true;
                                cx.notify();
                            })),
                    )
                    .child(self.button(cx, "설정 초기화", false, |p| p.desktop.confirm = true))
                    .when(d.confirm, |v| {
                        v.child(
                            self.palette
                                .sub("환경설정만 초기화할까요? 기기와 설치한 연동은 유지됩니다."),
                        )
                        .child(
                            row()
                                .child(
                                    self.button(cx, "취소", false, |p| p.desktop.confirm = false),
                                )
                                .child(
                                    div()
                                        .id("reset")
                                        .cursor_pointer()
                                        .p_2()
                                        .text_color(rgb(self.palette.error))
                                        .child(tr("초기화"))
                                        .on_click(cx.listener(|p, _, _, cx| {
                                            p.desktop.prefs = Default::default();
                                            p.integrations.restore(p.desktop.prefs.integrations);
                                            p.mode = theme::Mode::System;
                                            p.change_language(cx);
                                            p.desktop.cancel_retry();
                                            p.step(0);
                                            p.sync_mac();
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
            }
            _ => stack()
                .child(self.cat_banner())
                .child(heading("DeskCat"))
                .child(self.line("앱 버전").child(env!("CARGO_PKG_VERSION")))
                .child(self.button(cx, "권한 및 진단", false, |p| p.go(Page::Privacy))),
        }
    }
}
