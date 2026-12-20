use deskcat_core::*;

#[test]
fn new_controls_fit_one_ble_write() {
    for cmd in [
        "eyes heart",
        "eyes star",
        "eyes diamond",
        "eyes moon",
        "eyes wide",
        "size 60",
        "size 140",
        "attention 0",
        "attention 120",
        "beg",
    ] {
        assert!(Request::parse(cmd.as_bytes()).is_some(), "{cmd}");
    }
    for cmd in ["attention 121", "attention -1", "size 59", "size 141"] {
        assert!(Request::parse(cmd.as_bytes()).is_none());
    }
    let data = [3, 9, 35, 11, 0, 56, 228, 255, 140, 120];
    assert_eq!(Settings::decode(&data).unwrap().bytes().as_slice(), data);
}

#[test]
fn attention_resets_after_contact_and_stays_quiet_during_sleep() {
    let mut starts = std::collections::HashSet::new();
    for seed in 1..=10 {
        let mut cat = Cat::new(seed);
        cat.set_attention(1, 0);
        cat.react(Command::Wink, 55_000);
        for t in (56_000..115_000).step_by(1000) {
            cat.tick(t);
            assert_ne!(cat.state(t).name(), "beg");
        }
        let first = (115_000..=145_000)
            .step_by(100)
            .find(|&t| {
                cat.tick(t);
                cat.state(t).name() == "beg"
            })
            .unwrap();
        starts.insert(first);
        cat.react(Command::Look(10, 0), first + 50);
        assert_eq!(cat.state(first + 50), Command::Happy);
        cat.react(Command::Sleep, first + 3000);
        cat.tick(first + 150_000);
        assert_eq!(cat.state(first + 150_000), Command::Sleep);
        cat.react(Command::Wake, first + 151_000);
        cat.tick(first + 151_010);
        assert_eq!(cat.state(first + 151_010), Command::Idle);
        cat.set_attention(0, first + 152_000);
        cat.tick(first + 900_000);
        assert_eq!(cat.state(first + 900_000), Command::Idle);
    }
    assert!(starts.len() > 1);
}

#[test]
fn larger_eyes_grow_without_overrunning_the_screen() {
    let mut cat = Cat::new(12);
    for eyes in Eyes::ALL {
        cat.set_eyes(eyes);
        cat.set_size(60);
        let small = pixels(&mut cat, 0).iter().filter(|&&b| b != 0).count();
        cat.set_size(140);
        assert!(pixels(&mut cat, 0).iter().filter(|&&b| b != 0).count() > small * 2);
        for offset in [-20, 20] {
            cat.set_offset(offset);
            for cmd in [
                Command::Look(-100, 100),
                Command::Look(100, 100),
                Command::Happy,
                Command::Surprise,
                Command::Wink,
                Command::Dizzy,
            ] {
                cat.react(cmd, 10);
                pixels(&mut cat, 300);
            }
        }
        cat.react(Command::Idle, 0);
    }
}

#[test]
fn dizzy_is_animated_for_two_seconds_and_never_wakes_the_cat() {
    let cmd = Command::parse(b"dizzy").expect("shake reaction");
    let mut cat = Cat::new(1);
    cat.react(cmd, 0);
    assert_ne!(pixels(&mut cat, 300), pixels(&mut cat, 400));
    for offset in [-20, 20] {
        cat.set_offset(offset);
        let pose = cat.frame(500);
        let mut strips = vec![0; WIDTH * HEIGHT * 2];
        for (i, strip) in strips.chunks_mut(6 * WIDTH * 2).enumerate() {
            pose.render(i * 6, strip);
        }
        assert_eq!(strips, pixels(&mut cat, 500));
    }
    assert_eq!(cat.state(1999).name(), "dizzy");
    assert_eq!(cat.state(2000), Command::Idle);
    cat.react(Command::Sleep, 2200);
    cat.react(cmd, 2400);
    assert!(pixels(&mut cat, 2700).iter().all(|&c| c == 0));
}

#[test]
fn shakes_require_reversals_and_have_a_cooldown() {
    let mut detector = Shake::default();
    for n in 0..30 {
        assert!(!detector.sample(n * 33, [0, 0, 8192]));
    }
    for (i, x) in [9000, 0, 0, 0, 0, 0, 0, 0].into_iter().enumerate() {
        assert!(!detector.sample(1000 + i as u64 * 33, [x, 0, 8192]));
    }
    let mut reactions = Vec::new();
    for n in 0..12 {
        let now = 2000 + 100 * n;
        if detector.sample(now, [0, if n % 2 == 0 { 8000 } else { -8000 }, 8192]) {
            reactions.push(now);
        }
    }
    assert_eq!(reactions.len(), 1);
    for n in 0..35 {
        assert!(!detector.sample(6000 + n * 33, [0, 0, 8192 - (n as i16) * 210]));
    }
}

#[test]
fn rgb_commands_and_v2_packets_keep_all_three_channels() {
    for wire in ["rgb 255 0 127", "tint 0 1 0"] {
        assert!(Request::parse(wire.as_bytes()).is_some());
    }
    for wire in ["rgb 256 0 0", "rgb 0 1", "rgb -1 2 3", "tint 3 4 5 6"] {
        assert!(Request::parse(wire.as_bytes()).is_none());
    }
    let data = [2, 4, 100, 236, 1, 255, 0, 127];
    assert_eq!(Settings::decode(&data).unwrap().color, Some([255, 0, 127]));
}

#[test]
fn rgb565_eyes_use_selected_color_even_for_black() {
    let mut cat = Cat::new(1);
    for (color, want) in [
        ([255, 0, 0], 0xf800u16),
        ([0, 255, 0], 0x07e0),
        ([0, 0, 255], 0x001f),
        ([0, 0, 0], 0),
    ] {
        cat.set_color(color);
        let frame = pixels(&mut cat, 0);
        let i = 2 * (123 * WIDTH + 97);
        assert_eq!(frame[i..i + 2], want.to_be_bytes());
        if want == 0 {
            assert!(frame.iter().all(|b| *b == 0));
        }
    }
}

#[test]
fn every_style_has_a_distinct_silhouette_and_blinks() {
    let mut seen = std::collections::HashSet::new();
    for style in Eyes::ALL {
        let mut cat = Cat::new(8);
        cat.set_eyes(style);
        let mask = |p: Vec<u8>| {
            p.as_chunks::<2>()
                .0
                .iter()
                .map(|c| c != &[0, 0])
                .collect::<Vec<_>>()
        };
        let open = mask(pixels(&mut cat, 0));
        let shut = mask(pixels(&mut cat, 2190));
        assert!(shut.iter().filter(|&&v| v).count() * 3 < open.iter().filter(|&&v| v).count());
        assert!(seen.insert(open));
        for offset in [-20, 20] {
            cat.set_offset(offset);
            for cmd in [
                Command::Happy,
                Command::Surprise,
                Command::Look(-100, 0),
                Command::Look(100, 0),
            ] {
                cat.react(cmd, 3000);
                pixels(&mut cat, 3200);
            }
        }
    }
}

#[test]
fn long_press_advances_once_without_wink_on_release() {
    let mut key = BootButton::default();
    let mut eyes = Eyes::Oval;
    for _ in 0..10 {
        assert_eq!(key.sample(0, true, eyes), None);
        assert_eq!(key.sample(990, true, eyes), None);
        assert_eq!(
            key.sample(1010, true, eyes),
            Some(Request::Eyes(eyes.next()))
        );
        eyes = eyes.next();
        assert_eq!(key.sample(3000, true, eyes), None);
        assert_eq!(key.sample(3200, false, eyes), None);
    }
    assert_eq!(eyes, Eyes::Oval);
    key.sample(4000, true, eyes);
    assert_eq!(
        key.sample(4150, false, eyes),
        Some(Request::Face(Command::Wink))
    );
}

#[test]
fn settings_packet_preserves_signed_offset_and_rejects_unknown_versions() {
    let s = Settings::decode(&[1, 3, 75, 249, 1]).unwrap();
    assert_eq!(
        s,
        Settings {
            personal: None,
            color: None,
            eyes: Eyes::Cat,
            light: 75,
            offset: -7,
            asleep: true
        }
    );
    assert_eq!(
        s.bytes().as_slice(),
        [3, 3, 75, 249, 1, 56, 228, 255, 100, 10]
    );
    for bad in [[2, 3, 75, 0, 1], [1, 9, 75, 0, 0], [1, 0, 0, 0, 0]] {
        assert!(Settings::decode(&bad).is_none());
    }
}

#[test]
fn usb_session_start_discards_abandoned_partial_request() {
    let mut lines = Lines::default();
    let result: Vec<_> = b"lo\x02status\n"
        .iter()
        .filter_map(|&byte| lines.push(byte))
        .collect();
    assert_eq!(result, vec![Some(Request::Status)]);
}

#[test]
fn ble_terminal_line_endings_are_consistent() {
    assert_eq!(
        Request::parse(b"light 35\r\n"),
        Some(Request::Brightness(35))
    );
    assert_eq!(Request::parse(b"offset 11\n"), Some(Request::Offset(11)));
    assert_eq!(Request::parse(b"happy\nsleep"), None);
}

#[test]
fn eye_midpoint_compensates_for_the_wider_right_bezel() {
    let mut cat = Cat::new(13);
    let frame = pixels(&mut cat, 0);
    let xs: Vec<_> = frame
        .as_chunks::<2>()
        .0
        .iter()
        .enumerate()
        .filter_map(|(i, p)| (*p != [0, 0]).then_some(i % 280))
        .collect();
    assert_eq!(xs.iter().sum::<usize>() / xs.len(), 151);
}

#[test]
fn usb_discards_the_whole_overlong_line_then_resyncs() {
    let mut lines = Lines::default();
    let results: Vec<_> = b"status\r\n012345678901234567890wink\nhappy\n"
        .iter()
        .filter_map(|&b| lines.push(b))
        .collect();
    assert_eq!(
        results,
        vec![
            Some(Request::Status),
            None,
            Some(Request::Face(Command::Happy))
        ]
    );
}

#[test]
fn dimming_cannot_blank_the_screen_or_exceed_full_duty() {
    assert_eq!(Request::parse(b"light 20"), Some(Request::Brightness(20)));
    for b in [
        b"light 0".as_slice(),
        b"light 101",
        b"light 5 6",
        b"light -1",
    ] {
        assert_eq!(Request::parse(b), None);
    }
}

#[test]
fn missing_release_interrupt_does_not_repeat_the_gesture() {
    let mut touch = Touch::default();
    assert_eq!(
        touch.update(0, Some((279, 0))),
        Some(Command::Look(100, -100))
    );
    for t in (100..=1000).step_by(100) {
        touch.update(t, Some((0, 239)));
    }
    assert_eq!(touch.update(1050, None), None);
    assert_eq!(touch.update(1150, None), Some(Command::Surprise));
    assert_eq!(touch.update(1200, None), None);
}

#[test]
fn a_late_second_tap_starts_a_new_gesture() {
    let mut touch = Touch::default();
    touch.update(0, Some((50, 20)));
    touch.update(2000, Some((40, 30)));
    assert_eq!(touch.update(2200, None), Some(Command::Happy));
}

fn pixels(cat: &mut Cat, t: u64) -> Vec<u8> {
    let mut buf = vec![0; 280 * 240 * 2];
    cat.frame(t).render(0, &mut buf);
    buf
}

#[test]
fn one_ble_write_is_one_bounded_command() {
    assert_eq!(Command::parse(b"happy"), Some(Command::Happy));
    assert_eq!(
        Command::parse(b"look -100 25"),
        Some(Command::Look(-100, 25))
    );
    for bad in [
        b"look 101 3".as_slice(),
        b"wink sleep",
        b"\xff",
        b"look 2",
        b"look -1 0              ",
    ] {
        assert_eq!(Command::parse(bad), None);
    }
}

#[test]
fn eyes_move_and_blink_without_a_client() {
    let mut cat = Cat::new(7);
    let initial = pixels(&mut cat, 0);
    let lit = |p: &[u8]| {
        p.as_chunks::<2>()
            .0
            .iter()
            .filter(|&&c| c != [0, 0])
            .count()
    };
    assert!(lit(&initial) > 1500);
    assert!((0..280).any(|x| initial[2 * (120 * 280 + x) + 1] > 0));
    let mut blink = false;
    for i in 1..240 {
        let p = pixels(&mut cat, i * 33);
        blink |= lit(&p) < lit(&initial) / 3;
    }
    assert!(blink);
    assert_ne!(initial, pixels(&mut cat, 8000));
}

#[test]
fn remote_effects_expire_even_after_weeks_of_uptime() {
    let mut a = Cat::new(13);
    let mut b = Cat::new(13);
    let t = 5_000_000_000;
    a.react(Command::Happy, t);
    assert_ne!(pixels(&mut a, t + 220), pixels(&mut b, t + 220));
    assert_eq!(pixels(&mut a, t + 8000), pixels(&mut b, t + 8000));
}

#[test]
fn strips_reconstruct_frame_without_old_pixels() {
    let mut cat = Cat::new(99);
    cat.react(Command::Wink, 100);
    let pose = cat.frame(300);
    let mut full = vec![0; 280 * 240 * 2];
    pose.render(0, &mut full);
    let mut strips = vec![255; full.len()];
    for (i, s) in strips.chunks_mut(280 * 2 * 7).enumerate() {
        pose.render(i * 7, s)
    }
    assert_eq!(strips, full);
}

#[test]
fn landscape_touch_corners_and_release() {
    assert_eq!(touch_position(&[1, 0, 0, 0, 0], false), Some((0, 239)));
    assert_eq!(
        touch_position(&[1, 0x80, 239, 1, 23], false),
        Some((279, 0))
    );
    assert_eq!(touch_position(&[1, 0x80, 239, 1, 23], true), Some((0, 239)));
    assert_eq!(touch_position(&[0, 0, 0, 0, 0], false), None);
    assert_eq!(touch_position(&[1, 0, 250, 0, 0], false), None);
    assert_eq!(gesture(100), Command::Happy);
    assert_eq!(gesture(1200), Command::Surprise);
}

#[test]
fn sleep_stays_dark_across_idle_time_until_explicit_wake() {
    let mut cat = Cat::new(9);
    cat.react(Command::Sleep, 100);
    for t in [200, 9000, 10_000_000] {
        cat.react(Command::Happy, t);
        assert_eq!(cat.state(t), Command::Sleep);
        assert!(pixels(&mut cat, t).iter().all(|b| *b == 0));
    }
    cat.react(Command::parse(b"wake").unwrap(), 10_000_001);
    assert!(pixels(&mut cat, 10_000_002).iter().any(|b| *b != 0));
}

#[test]
fn accepts_shape_commands_over_both_transports() {
    for style in ["oval", "round", "square", "cat", "pixel"] {
        let wire = format!("eyes {style}");
        assert!(Request::parse(wire.as_bytes()).is_some());
        let mut lines = Lines::default();
        assert_eq!(
            format!("{wire}\n").bytes().find_map(|b| lines.push(b)),
            Some(Request::parse(wire.as_bytes()))
        );
    }
    assert_eq!(Request::parse(b"eyes invalid"), None);
}
