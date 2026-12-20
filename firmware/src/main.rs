mod display;
mod imu;
mod radio;
mod touch;

use deskcat_core::{BootButton, Cat, Command, Eyes, Lines, Request, Settings, Touch};
use esp_idf_svc::nvs::{EspDefaultNvs, EspDefaultNvsPartition};
use esp_idf_svc::{
    hal::{
        gpio::{PinDriver, Pull},
        i2c::{I2cConfig, I2cDriver},
        ledc::{LedcDriver, LedcTimerDriver, config::TimerConfig},
        peripherals::Peripherals,
        units::FromValueType,
        usb_serial::{UsbSerialConfig, UsbSerialDriver},
    },
    sys,
};
use std::{
    thread,
    time::{Duration, Instant},
};

const FLIP: bool = cfg!(feature = "flip");

fn main() -> anyhow::Result<()> {
    sys::link_patches();
    let p = Peripherals::take()?;
    let pins = p.pins;
    let mut hold = PinDriver::output(pins.gpio41)?;
    hold.set_high()?;
    let mut light = LedcDriver::new(
        p.ledc.channel0,
        LedcTimerDriver::new(p.ledc.timer0, &TimerConfig::new().frequency(5.kHz().into()))?,
        pins.gpio15,
    )?;
    let mut screen = display::Screen::new(
        p.spi2, pins.gpio6, pins.gpio7, pins.gpio5, pins.gpio4, pins.gpio8,
    )?;
    let mut cat = Cat::new(unsafe { sys::esp_random() });
    let store = EspDefaultNvsPartition::take_with(false)
        .and_then(|p| EspDefaultNvs::new(p, "deskcat", true))
        .map_err(|e| eprintln!("settings: {e}"))
        .ok();
    let mut config = Settings::default();
    if let Some(style) = store
        .as_ref()
        .and_then(|s| s.get_u8("eyes").ok().flatten())
        .and_then(|v| Eyes::ALL.get(v as usize))
    {
        config.eyes = *style;
    }
    cat.set_eyes(config.eyes);
    let mut saved_color = store
        .as_ref()
        .and_then(|s| s.get_u32("rgb").ok().flatten())
        .map(|value| {
            let [_, r, g, b] = value.to_be_bytes();
            [r, g, b]
        })
        .unwrap_or(deskcat_core::DEFAULT_COLOR);
    config.color = Some(saved_color);
    cat.set_color(saved_color);
    let mut personal = deskcat_core::Personal::default();
    if let Some(s) = &store {
        if let Ok(Some(size @ 60..=140)) = s.get_u8("size") {
            personal.size = size;
        }
        if let Ok(Some(minutes @ 0..=120)) = s.get_u8("attention") {
            personal.minutes = minutes;
        }
    }
    let mut saved_size = personal.size;
    config.personal = Some(personal);
    cat.set_size(personal.size);
    cat.set_attention(personal.minutes, 0);
    screen.draw(cat.frame(0))?;
    let max = light.get_max_duty();
    light.set_duty(max * 35 / 100)?;
    let mut usb = Lines::default();
    let mut port = UsbSerialDriver::new(
        p.usb_serial,
        pins.gpio19,
        pins.gpio20,
        &UsbSerialConfig::new(),
    )
    .map_err(|e| eprintln!("USB: {e}"))
    .ok();
    let mut bus = I2cDriver::new(
        p.i2c0,
        pins.gpio11,
        pins.gpio10,
        &I2cConfig::new().baudrate(400.kHz().into()),
    )
    .map_err(|e| eprintln!("I2C: {e}"))
    .ok();
    let mut sensor = bus.as_mut().and_then(|bus| {
        touch::Sensor::new(bus, pins.gpio13, pins.gpio14)
            .map_err(|e| eprintln!("touch: {e}"))
            .ok()
    });
    let mut motion = bus
        .as_mut()
        .and_then(|bus| imu::start(bus).map_err(|e| eprintln!("IMU: {e}")).ok())
        .map(|_| deskcat_core::Shake::default());
    let mut touch = Touch::default();
    let button = PinDriver::input(pins.gpio0, Pull::Up)?;
    let mut key = BootButton::default();
    let inbox = radio::Inbox::default();
    let mut publish = radio::start(inbox.clone(), config)
        .map_err(|e| eprintln!("BLE: {e}"))
        .ok();
    println!(
        "DeskCat ready: lcd=280x240 touch={} ble={} imu={} flip={FLIP}",
        sensor.is_some(),
        publish.is_some(),
        motion.is_some()
    );
    let start = Instant::now();
    let mut last_pose = None;
    let mut last_state = Command::Idle;
    let mut ble_preview = false;
    let mut size_preview = false;
    let mut petting = false;
    use esp_idf_svc::hal::adc::{
        attenuation::DB_12,
        oneshot::{
            AdcChannelDriver, AdcDriver,
            config::{AdcChannelConfig, Calibration},
        },
    };
    let adc = AdcDriver::new(p.adc1).ok();
    let mut battery = adc.as_ref().and_then(|a| {
        AdcChannelDriver::new(
            a,
            pins.gpio1,
            &AdcChannelConfig {
                attenuation: DB_12,
                calibration: Calibration::Curve,
                ..Default::default()
            },
        )
        .ok()
    });
    let mut sample_at = 0;
    let mut was_locked = false;
    loop {
        let tick = Instant::now();
        let now = start.elapsed().as_millis() as u64;
        let before = config;
        let disconnected = inbox.disconnected();
        if let Some(motion) = inbox.motion() {
            cat.link(motion, now);
        }
        let mv = if now >= sample_at {
            sample_at = now + 15000;
            battery.as_mut().map(|adc| {
                let mut sum = 0u32;
                for _ in 0..16 {
                    let Ok(v) = adc.read() else { return 0 };
                    sum += u32::from(v);
                }
                (sum * 3 / 16) as u16
            })
        } else {
            None
        };
        if disconnected && size_preview {
            personal.size = saved_size;
            cat.set_size(saved_size);
            size_preview = false;
        }
        if disconnected && ble_preview {
            config.color = Some(saved_color);
            cat.set_color(saved_color);
            ble_preview = false;
        }
        let button_request = key.sample(now, button.is_low(), config.eyes);
        let point = sensor
            .as_mut()
            .zip(bus.as_mut())
            .and_then(|(s, bus)| s.read(bus));
        let mut action = touch.update(now, point);
        if cat.state(now) == Command::Beg && point.is_some() {
            petting = true;
        }
        if petting {
            if point.is_some() {
                action = Some(Command::Happy);
            } else if action.is_some() {
                petting = false;
                action = Some(Command::Happy);
            }
        }
        if cat.state(now) == Command::Dizzy {
            action = None;
        }
        if !config.asleep
            && !cat.screen_locked()
            && let Some((detector, bus)) = motion.as_mut().zip(bus.as_mut())
            && let Ok(xyz) = imu::read(bus)
            && detector.sample(now, xyz)
        {
            action = Some(Command::Dizzy);
        }
        let mut reply = false;
        let mut request = None;
        if let Some(port) = port.as_mut().filter(|p| p.is_connected()) {
            let mut byte = [0u8];
            for _ in 0..24 {
                if !matches!(port.read(&mut byte, 0), Ok(1)) {
                    break;
                }
                if let Some(line) = usb.push(byte[0]) {
                    request = line;
                    reply = line.is_some();
                    if !reply {
                        println!("ERR command");
                    }
                    break;
                }
            }
        } else {
            usb = Lines::default();
        }
        if request.is_none() {
            request = button_request;
        }
        if request.is_none() {
            request = inbox.pop();
        }
        if !matches!(
            request,
            None | Some(
                Request::Status
                    | Request::Beat(..)
                    | Request::Spectrum(_)
                    | Request::Agent(..)
                    | Request::ScreenLock(_)
            )
        ) {
            cat.interacted(now);
        }
        match request {
            Some(Request::Beat(level, bass)) => cat.beat(level, bass, now),
            Some(Request::Spectrum(levels)) => cat.spectrum(levels, now),
            Some(Request::Agent(agent, signal)) => cat.agent(agent, signal, now),
            Some(Request::ScreenLock(locked)) => cat.screen_lock(locked),
            Some(Request::Size { percent, save }) => {
                size_preview = !reply && !save;
                personal.size = percent;
                if save && saved_size != percent {
                    if store
                        .as_ref()
                        .is_some_and(|s| s.set_u8("size", percent).is_ok())
                    {
                        saved_size = percent;
                    } else {
                        personal.size = saved_size;
                        println!("ERR size storage");
                        reply = false;
                    }
                }
                cat.set_size(personal.size);
            }
            Some(Request::Attention(minutes)) => {
                if personal.minutes == minutes
                    || store
                        .as_ref()
                        .is_some_and(|s| s.set_u8("attention", minutes).is_ok())
                {
                    personal.minutes = minutes;
                    cat.set_attention(minutes, now);
                } else {
                    println!("ERR attention storage");
                    reply = false;
                }
            }
            Some(Request::Color { rgb, save }) => {
                ble_preview = !reply && !save;
                cat.set_color(rgb);
                config.color = Some(rgb);
                if save && rgb != saved_color {
                    let [r, g, b] = rgb;
                    if let Some(s) = &store
                        && s.set_u32("rgb", u32::from_be_bytes([0, r, g, b])).is_ok()
                    {
                        saved_color = rgb;
                    } else {
                        config.color = Some(saved_color);
                        cat.set_color(saved_color);
                        println!("ERR color storage");
                        reply = false;
                    }
                }
            }
            Some(Request::Face(cmd)) => action = Some(cmd),
            Some(Request::Brightness(n)) => config.light = n,
            Some(Request::Offset(x)) => {
                config.offset = x;
                cat.set_offset(x);
            }
            Some(Request::Eyes(style)) if style != config.eyes => {
                config.eyes = style;
                cat.set_eyes(style);
                if let Some(s) = &store
                    && let Err(e) = s.set_u8("eyes", style as u8)
                {
                    eprintln!("settings: {e}");
                }
            }
            _ => {}
        }
        if let Some(cmd) = action {
            cat.react(cmd, now);
        }
        config.personal = Some(personal);
        cat.tick(now);
        let state = cat.state(now);
        config.asleep = state == Command::Sleep;
        if config.asleep != before.asleep
            || config.light != before.light
            || was_locked != cat.screen_locked()
        {
            was_locked = cat.screen_locked();
            let duty = if config.asleep || was_locked {
                0
            } else {
                (max * u32::from(config.light) / 100).max(1)
            };
            if let Err(e) = light.set_duty(duty) {
                eprintln!("ERR light {e}");
                reply = false;
            }
        }
        if reply {
            println!("OK {}", state.name());
        }
        let changed = state.name() != last_state.name()
            || (!config.asleep && action.is_some() && !matches!(state, Command::Look(..)));
        if (changed || before != config || mv.is_some())
            && let Some(send) = publish.as_mut()
        {
            send(
                changed.then_some(state.name()),
                (before != config).then_some(config),
                mv,
            );
        }
        if changed {
            println!("DeskCat: {}", state.name());
            last_state = state;
        }
        if cat.screen_locked() {
            last_pose = None;
            thread::sleep(Duration::from_millis(33));
            continue;
        }
        let pose = cat.frame(now);
        if last_pose != Some(pose) {
            match screen.draw(pose) {
                Ok(()) => last_pose = Some(pose),
                Err(e) => {
                    last_pose = None;
                    eprintln!("LCD: {e}");
                    thread::sleep(Duration::from_millis(100));
                }
            }
        }
        thread::sleep(
            Duration::from_millis(33)
                .saturating_sub(tick.elapsed())
                .max(Duration::from_millis(1)),
        );
    }
}
