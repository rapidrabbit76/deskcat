use crate::devices::Device;
use crate::permissions::{self, Bluetooth};
use anyhow::{Context, Result, bail};
use async_channel::{Receiver, Sender};
use btleplug::{
    api::{
        Central, CentralEvent, CentralState, Characteristic, Manager as _, Peripheral as _,
        ScanFilter, ValueNotification, WriteType,
    },
    platform::{Adapter, Manager, Peripheral},
};
use deskcat::{characteristic, subscribe_status};
use deskcat_core::Settings;
use deskcat_core::{CONTROL, SERVICE, SETTINGS, STATUS, TELEMETRY};
use futures_util::{Stream, StreamExt};
use std::{collections::BTreeMap, pin::Pin, time::Duration};
use tokio::time::{sleep, timeout};
use uuid::Uuid;

#[derive(Debug)]
pub enum Op {
    Scan,
    Connect(Device),
    Disconnect,
    Send(Uuid, String),
}
#[derive(Debug)]
pub enum Event {
    Power(bool),
    Found(Vec<Device>),
    Connected(Device, Settings),
    Disconnected,
    Settings(Uuid, Settings),
    Face(Uuid, String),
    Battery(Uuid, u16),
    Reactions(Uuid),
    Equalizer(Uuid),
    Error(String),
}
pub fn start() -> (Sender<Op>, Receiver<Event>) {
    let (requests, rx) = async_channel::bounded(8);
    let (tx, events) = async_channel::bounded(32);
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(worker(rx, tx));
    });
    (requests, events)
}

async fn scan(adapter: &Adapter) -> Result<Vec<Device>> {
    let service = Uuid::parse_str(SERVICE)?;
    let mut events = adapter.events().await?;
    adapter
        .start_scan(ScanFilter {
            services: vec![service],
        })
        .await?;
    let mut found = BTreeMap::new();
    let deadline = sleep(Duration::from_secs(4));
    tokio::pin!(deadline);
    loop {
        let id = tokio::select! {
            _=&mut deadline=>break,
            event=events.next()=>match event {
                Some(CentralEvent::DeviceDiscovered(id)|CentralEvent::DeviceUpdated(id)|CentralEvent::ServicesAdvertisement{id,..})=>id,
                None=>break,
                _=>continue,
            }
        };
        let Ok(p) = adapter.peripheral(&id).await else {
            continue;
        };
        let Ok(Some(info)) = p.properties().await else {
            continue;
        };
        if !info.services.contains(&service) {
            continue;
        }
        let Ok(id) = id.to_string().parse::<Uuid>() else {
            continue;
        };
        let name = info
            .advertisement_name
            .or(info.local_name)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "DeskCat".into());
        found.insert(id, Device { id, name });
    }
    adapter.stop_scan().await?;
    Ok(found.into_values().collect())
}

struct Link {
    equalizer: bool,
    reactions: bool,
    battery: Option<u16>,
    id: Uuid,
    p: Peripheral,
    control: Characteristic,
    notifications: Pin<Box<dyn Stream<Item = ValueNotification> + Send>>,
}

async fn disconnect(p: &Peripheral) -> Result<()> {
    timeout(Duration::from_secs(4), p.disconnect())
        .await
        .context("연결 해제 시간 초과")??;
    Ok(())
}

async fn connect(adapter: &Adapter, id: Uuid) -> Result<(Link, Settings)> {
    let p = adapter
        .retrieve_peripherals(btleplug::api::RetrievePeripheralsOptions {
            identifiers: Some(vec![id.into()]),
            services: None,
        })
        .await?
        .into_iter()
        .find(|p| p.id() == id.into())
        .context("기기가 근처에 있는지 확인하세요.")?;
    let result = timeout(Duration::from_secs(45), async {
        timeout(Duration::from_secs(10), p.connect())
            .await
            .context("기기 연결 시간 초과")??;
        p.discover_services().await?;
        let control = characteristic(&p, CONTROL)?;
        let settings = characteristic(&p, SETTINGS)?;
        let notifications = p.notifications().await?;
        subscribe_status(&p)
            .await
            .context("Bluetooth 페어링을 확인하세요.")?;
        p.subscribe(&settings).await?;
        let config = Settings::decode(&p.read(&settings).await?)
            .context("지원하지 않는 설정 형식입니다.")?;
        let mut battery = None;
        if let Ok(c) = characteristic(&p, TELEMETRY) {
            let _ = p.subscribe(&c).await;
            battery = p
                .read(&c)
                .await
                .ok()
                .and_then(|b| b.try_into().ok())
                .map(u16::from_le_bytes);
        }
        // macOS can retain the previous GATT table after a firmware update.
        let equalizer = p
            .write(&control, b"eq 0000000", WriteType::WithResponse)
            .await
            .is_ok();
        let reactions = equalizer
            || battery.is_some()
            || p.write(&control, b"beat 0 0", WriteType::WithResponse)
                .await
                .is_ok();
        Ok((
            Link {
                equalizer,
                reactions,
                battery,
                id,
                p: p.clone(),
                control,
                notifications,
            },
            config,
        ))
    })
    .await
    .context("페어링 시간 초과")
    .and_then(|r| r);
    if result.is_err() {
        let _ = disconnect(&p).await;
    }
    result
}

async fn event(link: &mut Link) -> Result<Event> {
    loop {
        let Some(v) = link.notifications.next().await else {
            bail!("연결이 끊어졌습니다.")
        };
        if v.uuid == Uuid::parse_str(SETTINGS)? {
            return Ok(Event::Settings(
                link.id,
                Settings::decode(&v.value).context("설정 형식 오류")?,
            ));
        }
        if v.uuid == Uuid::parse_str(STATUS)? {
            return Ok(Event::Face(link.id, String::from_utf8(v.value)?));
        }
        if v.uuid == Uuid::parse_str(TELEMETRY)?
            && let Ok(bytes) = v.value.try_into()
        {
            return Ok(Event::Battery(link.id, u16::from_le_bytes(bytes)));
        }
    }
}

const ACCESS: &str = "Mac의 Bluetooth 권한과 전원을 확인하세요.";
const CONNECTION: &str = "Bluetooth 연결을 확인하세요.";
const START_TIMEOUT: &str = "Bluetooth 초기화 시간 초과";

fn can_start(op: &Op, access: Bluetooth) -> bool {
    match op {
        Op::Scan => matches!(access, Bluetooth::Allowed | Bluetooth::Unknown),
        Op::Connect(_) => access == Bluetooth::Allowed,
        Op::Disconnect | Op::Send(..) => false,
    }
}

async fn next_power(
    changes: &mut (impl Stream<Item = CentralEvent> + Unpin),
    access: impl Fn() -> Bluetooth,
) -> Result<bool> {
    while let Some(change) = changes.next().await {
        match change {
            CentralEvent::StateUpdate(CentralState::PoweredOn) => return Ok(true),
            CentralEvent::StateUpdate(CentralState::PoweredOff) => return Ok(false),
            CentralEvent::StateUpdate(CentralState::Unknown)
                if matches!(access(), Bluetooth::Denied | Bluetooth::Restricted) =>
            {
                bail!(ACCESS)
            }
            _ => continue,
        }
    }
    bail!(CONNECTION)
}

async fn session(rx: &Receiver<Op>, tx: &Sender<Event>, first: Op) -> Result<()> {
    if !can_start(&first, permissions::bluetooth()) {
        bail!(ACCESS);
    }
    // adapters() itself waits for CoreBluetooth's first delegate callback.
    let (adapter, mut power, mut on) = timeout(Duration::from_secs(30), async {
        let manager = Manager::new().await?;
        let adapter = manager
            .adapters()
            .await?
            .into_iter()
            .next()
            .context(ACCESS)?;
        let mut power = adapter.events().await?;
        let state = adapter.adapter_state().await?;
        if matches!(
            permissions::bluetooth(),
            Bluetooth::Denied | Bluetooth::Restricted
        ) {
            bail!(ACCESS);
        }
        let on = match state {
            CentralState::PoweredOn => true,
            CentralState::PoweredOff => false,
            CentralState::Unknown => next_power(&mut power, permissions::bluetooth).await?,
        };
        Ok((adapter, power, on))
    })
    .await
    .context(START_TIMEOUT)??;
    let mut pending = Some(first);
    loop {
        tx.send(Event::Power(on)).await?;
        if !on {
            pending = None;
            tx.send(Event::Error(ACCESS.into())).await?;
            while !on {
                tokio::select! {
                    state = next_power(&mut power, permissions::bluetooth) => on = state?,
                    op = rx.recv() => match op {
                        Err(_) => return Ok(()),
                        Ok(Op::Disconnect) => tx.send(Event::Disconnected).await?,
                        Ok(Op::Send(..)) => (),
                        Ok(_) => tx.send(Event::Error(ACCESS.into())).await?,
                    }
                }
            }
            continue;
        }
        if permissions::bluetooth() != Bluetooth::Allowed {
            bail!(ACCESS);
        }
        let running = powered_session(&adapter, rx, tx, pending.take());
        tokio::pin!(running);
        while on {
            tokio::select! {
                biased;
                state = next_power(&mut power, permissions::bluetooth) => on = state?,
                result = &mut running => return result,
            }
        }
    }
}

async fn powered_session(
    adapter: &Adapter,
    rx: &Receiver<Op>,
    tx: &Sender<Event>,
    mut next: Option<Op>,
) -> Result<()> {
    let mut changes = adapter.events().await?;
    let mut active: Option<Link> = None;
    loop {
        let op = if let Some(op) = next.take() {
            op
        } else if let Some(link) = active.as_mut() {
            tokio::select! {
                op=rx.recv()=>match op {Ok(op)=>op,Err(_)=>break},
                e=event(link)=>{tx.send(e?).await?;continue;},
                change=changes.next()=>{
                    match change {
                        Some(CentralEvent::DeviceDisconnected(id)) if id==link.p.id()=>bail!("연결이 끊어졌습니다. 기기를 다시 선택하세요."),
                        None=>bail!("Bluetooth 연결을 확인하세요."),
                        _=>continue,
                    }
                }
            }
        } else {
            match rx.recv().await {
                Ok(op) => op,
                Err(_) => break,
            }
        };
        let reply = match op {
            Op::Scan => Event::Found(scan(adapter).await?),
            Op::Disconnect | Op::Connect(_) => {
                if let Some(old) = active.take() {
                    disconnect(&old.p).await?;
                }
                if let Op::Connect(device) = op {
                    let (link, config) = connect(adapter, device.id).await?;
                    changes = adapter.events().await?;
                    let battery = link.battery;
                    let reactions = link.reactions;
                    let equalizer = link.equalizer;
                    let id = device.id;
                    active = Some(link);
                    tx.send(Event::Connected(device, config)).await?;
                    if equalizer {
                        tx.send(Event::Equalizer(id)).await?;
                    }
                    if let Some(mv) = battery {
                        tx.send(Event::Battery(id, mv)).await?;
                    } else if reactions {
                        tx.send(Event::Reactions(id)).await?;
                    }
                    continue;
                } else {
                    Event::Disconnected
                }
            }
            Op::Send(id, cmd) => {
                let Some(link) = active.as_ref().filter(|l| l.id == id) else {
                    continue;
                };
                if let Err(e) = timeout(
                    Duration::from_secs(5),
                    link.p
                        .write(&link.control, cmd.as_bytes(), WriteType::WithResponse),
                )
                .await
                .context("응답 시간 초과")
                .and_then(|r| Ok(r?))
                {
                    let _ = disconnect(&link.p).await;
                    return Err(e);
                }
                continue;
            }
        };
        tx.send(reply).await?;
    }
    if let Some(link) = active {
        let _ = disconnect(&link.p).await;
    }
    Ok(())
}

async fn worker(rx: Receiver<Op>, tx: Sender<Event>) {
    while let Ok(op) = rx.recv().await {
        match op {
            Op::Send(..) => continue,
            Op::Disconnect => {
                if tx.send(Event::Disconnected).await.is_err() {
                    break;
                }
                continue;
            }
            _ => (),
        }
        if let Err(e) = session(&rx, &tx, op).await
            && tx
                .send(Event::Error(
                    e.downcast_ref::<&str>()
                        .copied()
                        .unwrap_or(CONNECTION)
                        .into(),
                ))
                .await
                .is_err()
        {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_scan_can_request_access() {
        let connect = Op::Connect(Device {
            id: Uuid::nil(),
            name: String::new(),
        });
        assert!(can_start(&Op::Scan, Bluetooth::Unknown));
        assert!(!can_start(&connect, Bluetooth::Unknown));
        for denied in [Bluetooth::Denied, Bluetooth::Restricted] {
            assert!(!can_start(&Op::Scan, denied));
            assert!(!can_start(&connect, denied));
        }
        assert!(can_start(&connect, Bluetooth::Allowed));
        assert!(!can_start(&Op::Disconnect, Bluetooth::Allowed));
        assert!(!can_start(
            &Op::Send(Uuid::nil(), String::new()),
            Bluetooth::Allowed
        ));
    }

    #[tokio::test]
    async fn power_wait_skips_unknown_and_reports_off_separately() {
        use CentralState::*;
        let mut changes = futures_util::stream::iter([
            CentralEvent::StateUpdate(Unknown),
            CentralEvent::StateUpdate(PoweredOff),
            CentralEvent::StateUpdate(PoweredOn),
        ]);
        let allowed = || Bluetooth::Allowed;
        assert!(!next_power(&mut changes, allowed).await.unwrap());
        assert!(next_power(&mut changes, allowed).await.unwrap());
        assert!(next_power(&mut changes, allowed).await.is_err());
        let mut denied = futures_util::stream::iter([CentralEvent::StateUpdate(Unknown)]);
        assert_eq!(
            next_power(&mut denied, || Bluetooth::Denied)
                .await
                .unwrap_err()
                .to_string(),
            ACCESS
        );
    }

    #[test]
    #[ignore = "requires a powered DeskCat; DESKCAT_BLE_NAME selects the board"]
    fn live_control_and_reconnect() {
        let target = std::env::var("DESKCAT_BLE_NAME").unwrap();
        let (tx, rx) = start();
        let next = || loop {
            let e = rx.recv_blocking().unwrap();
            println!("{e:?}");
            if !matches!(
                e,
                Event::Power(_) | Event::Battery(..) | Event::Reactions(_) | Event::Equalizer(_)
            ) {
                break e;
            }
        };
        tx.send_blocking(Op::Scan).unwrap();
        let Event::Found(all) = next() else {
            panic!("scan failed")
        };
        let mut matches = all.into_iter().filter(|d| d.name == target);
        let d = matches.next().expect("target missing");
        assert!(matches.next().is_none());
        let mut saved = None;
        for round in 0..2 {
            tx.send_blocking(Op::Connect(d.clone())).unwrap();
            let Event::Connected(device, s) = next() else {
                panic!("connection failed")
            };
            assert_eq!(device.id, d.id);
            let original = s.color.expect("RGB firmware required");
            if let Some(color) = saved {
                assert_eq!(
                    original, color,
                    "disconnect must discard an unfinished preview"
                );
            }
            if round == 0 {
                if let Some(personal) = s.personal {
                    let mut adjusted = personal;
                    adjusted.minutes = if personal.minutes == 120 { 0 } else { 120 };
                    for target in [adjusted, personal] {
                        tx.send_blocking(Op::Send(d.id, format!("attention {}", target.minutes)))
                            .unwrap();
                        assert!(
                            matches!(next(),Event::Settings(id,cfg) if id==d.id && cfg.personal==Some(target))
                        );
                    }
                    adjusted = personal;
                    adjusted.size = if personal.size == 140 { 60 } else { 140 };
                    for (command, target) in [("scale", adjusted), ("size", personal)] {
                        tx.send_blocking(Op::Send(d.id, format!("{command} {}", target.size)))
                            .unwrap();
                        assert!(
                            matches!(next(),Event::Settings(id,cfg) if id==d.id && cfg.personal==Some(target))
                        );
                    }
                }
                let sample = if original == [0, 255, 17] {
                    [255, 0, 17]
                } else {
                    [0, 255, 17]
                };
                for (cmd, rgb) in [("tint", sample), ("rgb", original)] {
                    let [r, g, b] = rgb;
                    tx.send_blocking(Op::Send(d.id, format!("{cmd} {r} {g} {b}")))
                        .unwrap();
                    let Event::Settings(id, received) = next() else {
                        panic!("missing RGB notification")
                    };
                    assert_eq!((id, received.color), (d.id, Some(rgb)));
                }
            }
            for eyes in [s.eyes.next(), s.eyes] {
                tx.send_blocking(Op::Send(d.id, format!("eyes {}", eyes.name())))
                    .unwrap();
                loop {
                    match next() {
                        Event::Settings(id, received) => {
                            assert_eq!(id, d.id);
                            assert_eq!(received.eyes, eyes);
                            break;
                        }
                        Event::Face(..) => {}
                        e => panic!("{e:?}"),
                    }
                }
            }
            if round == 0 {
                saved = Some(original);
                let preview = if original == [23, 45, 67] {
                    "tint 67 45 23"
                } else {
                    "tint 23 45 67"
                };
                tx.send_blocking(Op::Send(d.id, preview.into())).unwrap();
                assert!(matches!(next(),Event::Settings(_,cfg) if cfg.color!=saved));
            }
            tx.send_blocking(Op::Disconnect).unwrap();
            assert!(matches!(next(), Event::Disconnected));
        }
    }
}
