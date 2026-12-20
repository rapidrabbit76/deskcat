use super::*;
use std::{
    fs, io,
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::Path,
    time::{Duration, Instant},
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

#[derive(Default)]
pub struct Reactions {
    target: Option<Uuid>,
    last: Option<(&'static str, Duration)>,
    wink: Option<Duration>,
}

impl Reactions {
    fn command(
        &mut self,
        id: Uuid,
        signal: &str,
        now: Duration,
        legacy: bool,
    ) -> Option<&'static str> {
        if self.target != Some(id) {
            *self = Self {
                target: Some(id),
                ..Default::default()
            };
        }
        let (name, cmd, hold) = match signal {
            "start" => ("start", "look 0 -65", 2),
            "tool" => ("tool", "wink", 12),
            "done" => ("done", "happy", 2),
            "error" => ("error", "dizzy", 3),
            "failed" => ("failed", "dizzy", 3),
            "ask" => ("ask", if legacy { "surprise" } else { "beg" }, 3),
            _ => return None,
        };
        if let Some((prev, at)) = self.last {
            let age = now.saturating_sub(at).as_secs();
            if (prev == name && age < hold)
                || (prev == "failed" && age < 2 && name == "done")
                || (matches!(name, "start" | "tool") && age < 2)
                || (prev == "ask" && name == "tool" && age < 6)
            {
                return None;
            }
        }
        if name == "tool" {
            if self
                .wink
                .is_some_and(|at| now.saturating_sub(at).as_secs() < 12)
            {
                return None;
            }
            self.wink = Some(now);
        }
        self.last = Some((name, now));
        Some(cmd)
    }
}

impl Panel {
    pub fn coding_event(&mut self, signal: &str, now: Duration) {
        let (source, signal) = if let Some((name, event)) = signal.split_once(' ') {
            let Some(agent) = deskcat_core::Agent::parse(name) else {
                return;
            };
            if !matches!(
                event,
                "start" | "tool" | "ask" | "done" | "failed" | "error"
            ) {
                return;
            }
            let row = &mut self.integrations.agents[agent as usize];
            row.last = Some(Instant::now());
            if !row.enabled {
                return;
            }
            (Some(agent), event)
        } else {
            (None, signal)
        };
        let Some((id, s)) = self.devices.connection else {
            return;
        };
        let terminal = matches!(signal, "done" | "failed" | "ask" | "error");
        if terminal && let Some(a) = source {
            self.integrations.work(a, signal);
        }
        if let Some(a) = source
            && let Some(idx) = crate::settings::SIGNALS
                .iter()
                .position(|(key, _)| *key == signal)
        {
            self.desktop.record(crate::settings::SIGNALS[idx].1);
            if !self.desktop.prefs.events[a as usize][idx] {
                if terminal && self.integrations.supported {
                    let _ = self
                        .sender
                        .try_send(Op::Send(id, format!("agent {} stop", a.id())));
                }
                return;
            }
            self.desktop.agent_until =
                Instant::now() + Duration::from_secs(if signal == "ask" { 6 } else { 2 });
        }
        if s.asleep
            || self.integrations.sent_lock
            || (source.is_none() && self.integrations.music_active())
        {
            return;
        }
        let busy = self.busy.is_some() || self.drag.is_some() || self.sender.len() >= 2;
        if busy && (!terminal || source.is_none() || !self.integrations.supported) {
            return;
        }
        let reactions = if let Some(a) = source {
            &mut self.integrations.agents[a as usize].reactions
        } else {
            &mut self.reactions
        };
        if let Some(cmd) = reactions.command(id, signal, now, s.personal.is_none()) {
            let command = if let Some(agent) = source.filter(|_| self.integrations.supported) {
                self.integrations.work(agent, signal);
                if let Some(event) = deskcat_core::Signal::parse(signal) {
                    self.preview_cat.agent(
                        agent,
                        event,
                        self.desktop.started.elapsed().as_millis() as u64,
                    );
                }
                format!("agent {} {signal}", agent.id())
            } else {
                cmd.into()
            };
            if busy && let Some(a) = source {
                self.integrations.deferred = Some((a, command, Instant::now()));
            } else {
                let _ = self.sender.try_send(Op::Send(id, command));
            }
        }
    }

    pub fn listen(&mut self, dir: &Path, cx: &mut Context<Self>) {
        let events = match bind(dir) {
            Ok(events) => events,
            Err(e) => {
                self.error = Some(format!("코딩 연동을 시작할 수 없습니다: {e}"));
                return;
            }
        };
        let started = Instant::now();
        cx.spawn(async move |this, cx| {
            while let Ok(signal) = events.recv().await {
                if this
                    .update(cx, |panel, cx| {
                        panel.coding_event(&signal, started.elapsed());
                        if panel.visible_updates() {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
}

fn bind(dir: &Path) -> io::Result<async_channel::Receiver<String>> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    let path = dir.join("events.sock");
    if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_socket())
        && UnixStream::connect(&path).is_err_and(|e| e.kind() == io::ErrorKind::ConnectionRefused)
    {
        fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(&path)?;
    listener.set_nonblocking(true)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let (tx, rx) = async_channel::bounded(16);
    std::thread::Builder::new()
        .name("deskcat-events".into())
        .spawn(move || {
            runtime.block_on(receive(listener, tx));
            let _ = fs::remove_file(path);
        })?;
    Ok(rx)
}

async fn receive(listener: UnixListener, tx: async_channel::Sender<String>) {
    let Ok(listener) = tokio::net::UnixListener::from_std(listener) else {
        return;
    };
    loop {
        let client = tokio::select! {
            _=tx.closed()=>break,
            result=listener.accept()=>match result {Ok((client,_))=>client,Err(_)=>break},
        };
        let mut line = String::new();
        let mut input = BufReader::new(client.take(24));
        if let Ok(Ok(_)) =
            tokio::time::timeout(Duration::from_millis(100), input.read_line(&mut line)).await
            && line.ends_with('\n')
        {
            line.pop();
            let _ = tx.try_send(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tagged_events_reach_only_enabled_integrations() {
        let (tx, rx) = async_channel::bounded(8);
        let mut p = Panel::new(tx, None);
        let id = Uuid::from_u128(12);
        p.devices.connection = Some((id, Settings::default()));
        p.receive(Event::Battery(id, 3820));
        p.coding_event("codex start", Duration::ZERO);
        assert!(matches!(rx.try_recv(),Ok(Op::Send(_,s)) if s=="agent codex start"));
        p.integrations.agents[2].enabled = false;
        p.coding_event("codex done", Duration::from_secs(4));
        assert!(rx.is_empty());
        p.coding_event("claude done", Duration::from_secs(5));
        assert!(matches!(rx.try_recv(),Ok(Op::Send(_,s)) if s=="agent claude done"));
        p.receive(Event::Disconnected);
        assert!(p.integrations.battery.is_none());
    }
    #[test]
    #[ignore = "requires an awake DeskCat and installed hook helper"]
    fn hook_to_bluetooth_notification() {
        let target = std::env::var("DESKCAT_BLE_NAME").unwrap();
        let (tx, events) = radio::start();
        let mut panel = Panel::new(tx, None);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let next = || {
            rt.block_on(async {
                tokio::time::timeout(Duration::from_secs(15), events.recv())
                    .await
                    .unwrap()
                    .unwrap()
            })
        };
        panel.send(Op::Scan);
        while panel.busy.is_some() {
            panel.receive(next());
        }
        panel.desktop.auth = permissions::bluetooth();
        let (&id, name) = panel
            .devices
            .nearby
            .iter()
            .find(|(_, name)| **name == target)
            .expect("not found");
        panel.send(Op::Connect(Device {
            id,
            name: name.clone(),
        }));
        panel.receive(next());
        assert_eq!(panel.devices.connection.unwrap().0, id);
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        let dir = PathBuf::from(format!("/tmp/dc-hook-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let incoming = bind(&dir.join("Library/Application Support/DeskCat/hooks")).unwrap();
        let helper = home.join(".local/bin/deskcat-event");
        for (i, (event, face)) in [
            ("start", "look"),
            ("tool", "wink"),
            ("ask", "beg"),
            ("error", "dizzy"),
            ("done", "happy"),
        ]
        .into_iter()
        .enumerate()
        {
            assert!(
                std::process::Command::new(&helper)
                    .arg(event)
                    .env("HOME", &dir)
                    .status()
                    .unwrap()
                    .success()
            );
            let signal = rt.block_on(async {
                tokio::time::timeout(Duration::from_secs(2), incoming.recv())
                    .await
                    .unwrap()
                    .unwrap()
            });
            panel.coding_event(&signal, Duration::from_secs(i as u64 * 15));
            loop {
                match next() {
                    Event::Face(device, name) if name == face => {
                        assert_eq!(device, id);
                        println!("{event} -> {name}");
                        break;
                    }
                    Event::Face(_, _)
                    | Event::Battery(..)
                    | Event::Reactions(_)
                    | Event::Equalizer(_) => {}
                    other => panic!("{other:?}"),
                }
            }
        }
        panel.send(Op::Disconnect);
        drop(incoming);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn local_stream_routes_only_the_explicit_event_to_the_active_ble_queue() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("dc-{}", std::process::id()));
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let rx = bind(&dir).unwrap();
        assert_eq!(
            fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert!(bind(&dir).is_err());
        let (tx, commands) = async_channel::bounded(8);
        let mut p = Panel::new(tx, None);
        let id = Uuid::from_u128(3);
        p.devices.connection = Some((id, Settings::default()));
        let socket = dir.join("events.sock");
        for msg in ["sleep\n", "error\n", "done\n"] {
            UnixStream::connect(&socket)
                .unwrap()
                .write_all(msg.as_bytes())
                .unwrap();
            let signal = rt.block_on(async {
                tokio::time::timeout(Duration::from_secs(1), rx.recv())
                    .await
                    .unwrap()
                    .unwrap()
            });
            p.coding_event(&signal, Duration::from_secs(8));
        }
        assert!(matches!(commands.try_recv(),Ok(Op::Send(i,s)) if i==id && s=="dizzy"));
        assert!(matches!(commands.try_recv(),Ok(Op::Send(i,s)) if i==id && s=="happy"));
        assert!(commands.is_empty());
        fs::remove_file(socket).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn coding_signals_are_bounded_and_only_reach_the_awake_selection() {
        let (tx, rx) = async_channel::bounded(16);
        let mut p = Panel::new(tx, None);
        let id = Uuid::from_u128(7);
        let at = |s| Duration::from_secs(s);
        p.coding_event("done", at(0));
        p.devices.connection = Some((
            id,
            Settings {
                asleep: true,
                ..Default::default()
            },
        ));
        p.coding_event("ask", at(1));
        p.devices.connection = Some((id, Settings::default()));
        p.coding_event("wake", at(2));
        p.coding_event("rgb 0 0 0", at(2));
        assert!(rx.is_empty());
        let command = || match rx.try_recv().unwrap() {
            Op::Send(target, c) => {
                assert_eq!(target, id);
                c
            }
            other => panic!("{other:?}"),
        };
        p.coding_event("start", at(3));
        assert_eq!(command(), "look 0 -65");
        for _ in 0..50 {
            p.coding_event("tool", at(7));
        }
        assert_eq!(command(), "wink");
        assert!(rx.is_empty());
        p.coding_event("ask", at(8));
        assert_eq!(command(), "beg");
        p.coding_event("error", at(10));
        assert_eq!(command(), "dizzy");
        p.coding_event("tool", at(11));
        assert!(rx.is_empty());
        p.coding_event("done", at(13));
        assert_eq!(command(), "happy");
        p.coding_event("failed", at(14));
        assert_eq!(command(), "dizzy");
        p.coding_event("done", at(14));
        assert!(rx.is_empty());
        p.coding_event("ask", at(20));
        assert_eq!(command(), "beg");
        p.devices.connection = Some((Uuid::from_u128(8), Settings::default()));
        p.coding_event("ask", at(20));
        assert!(matches!(rx.try_recv(),Ok(Op::Send(i,_)) if i==Uuid::from_u128(8)));
    }
}
