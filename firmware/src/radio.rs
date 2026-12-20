use deskcat_core::{CONTROL, LinkMotion, Request, SERVICE, SETTINGS, STATUS, Settings, TELEMETRY};
use esp32_nimble::{
    BLEAdvertisementData, BLEDevice, NimbleProperties as Props,
    enums::{AuthReq, SecurityIOCap},
    utilities::BleUuid,
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Default)]
pub struct Inbox(
    Arc<Mutex<VecDeque<Request>>>,
    Arc<AtomicBool>,
    Arc<Mutex<Option<LinkMotion>>>,
);

impl Inbox {
    pub fn motion(&self) -> Option<LinkMotion> {
        self.2.lock().ok()?.take()
    }
    fn offer(&self, req: Request) -> bool {
        if matches!(req, Request::Beat(..) | Request::Spectrum(_)) {
            if let Ok(mut q) = self.0.try_lock() {
                q.retain(|r| !matches!(r, Request::Beat(..) | Request::Spectrum(_)));
                if q.is_empty() {
                    q.push_back(req);
                }
            }
            return true;
        }
        let Ok(mut q) = self.0.lock() else {
            return false;
        };
        q.retain(|r| !matches!(r, Request::Beat(..) | Request::Spectrum(_)));
        if q.len() >= 8 {
            return false;
        }
        q.push_back(req);
        true
    }
    pub fn pop(&self) -> Option<Request> {
        self.0.try_lock().ok()?.pop_front()
    }
    pub fn disconnected(&self) -> bool {
        self.1.swap(false, Ordering::AcqRel)
    }
}

pub fn start(
    tx: Inbox,
    initial: Settings,
) -> anyhow::Result<impl FnMut(Option<&str>, Option<Settings>, Option<u16>)> {
    let id = BleUuid::from_uuid128_string(SERVICE)?;
    let radio = BLEDevice::take();
    radio
        .security()
        .set_auth(AuthReq::Bond | AuthReq::Sc)
        .set_io_cap(SecurityIOCap::NoInputNoOutput)
        .resolve_rpa();
    let addr = radio.get_addr()?.as_be_bytes();
    let name = format!("Cat-{:02X}{:02X}", addr[4], addr[5]);
    BLEDevice::set_device_name(&name)?;
    let server = radio.get_server();
    server.advertise_on_disconnect(true);
    let motion = tx.2.clone();
    let returning = Arc::new(AtomicBool::new(false));
    let known = returning.clone();
    server.on_connect(move |_, peer| {
        known.store(
            peer.bonded()
                || BLEDevice::take()
                    .bonded_addresses()
                    .is_ok_and(|v| v.contains(&peer.id_address())),
            Ordering::Release,
        );
        *motion.lock().unwrap() = Some(LinkMotion::Searching);
    });
    let motion = tx.2.clone();
    server.on_authentication_complete(move |_, peer, result| {
        *motion.lock().unwrap() = Some(if result.is_err() || !peer.encrypted() {
            LinkMotion::Failed
        } else if returning.load(Ordering::Acquire) {
            LinkMotion::Returning
        } else {
            LinkMotion::Paired
        });
    });
    let session = tx.clone();
    server.on_disconnect(move |_, _| {
        if let Ok(mut queue) = session.0.lock() {
            queue.retain(|req| {
                !matches!(
                    req,
                    Request::Color { save: false, .. }
                        | Request::Size { save: false, .. }
                        | Request::Beat(..)
                        | Request::Spectrum(_)
                        | Request::Agent(..)
                        | Request::ScreenLock(_)
                )
            });
        }
        session.1.store(true, Ordering::Release);
        let mut last = session.2.lock().unwrap();
        if !matches!(*last, Some(LinkMotion::Failed)) {
            *last = Some(LinkMotion::Lost);
        }
    });
    let service = server.create_service(id);
    let control = service.lock().create_characteristic(
        BleUuid::from_uuid128_string(CONTROL)?,
        Props::WRITE | Props::WRITE_ENC,
    );
    control
        .lock()
        .on_write(move |args| match Request::parse(args.recv_data()) {
            Some(Request::Status) => args.reject_with_error_code(0x80),
            Some(command) if tx.offer(command) => {}
            Some(_) => args.reject_with_error_code(0x11),
            None => args.reject_with_error_code(0x80),
        });
    let status = service.lock().create_characteristic(
        BleUuid::from_uuid128_string(STATUS)?,
        Props::READ | Props::READ_ENC | Props::NOTIFY,
    );
    status.lock().set_value(b"idle");
    let settings = service.lock().create_characteristic(
        BleUuid::from_uuid128_string(SETTINGS)?,
        Props::READ | Props::READ_ENC | Props::NOTIFY,
    );
    settings.lock().set_value(&initial.bytes());
    let battery = service.lock().create_characteristic(
        BleUuid::from_uuid128_string(TELEMETRY)?,
        Props::READ | Props::READ_ENC | Props::NOTIFY,
    );
    battery.lock().set_value(&[0, 0]);
    let mut ad = radio.get_advertising().lock();
    ad.set_data(BLEAdvertisementData::new().name(&name).add_service_uuid(id))?;
    ad.start()?;
    Ok(
        move |name: Option<&str>, config: Option<Settings>, mv: Option<u16>| {
            if let Some(mv) = mv {
                battery.lock().set_value(&mv.to_le_bytes()).notify();
            }
            if let Some(name) = name {
                status.lock().set_value(name.as_bytes()).notify();
            }
            if let Some(config) = config {
                settings.lock().set_value(&config.bytes()).notify();
            }
        },
    )
}
