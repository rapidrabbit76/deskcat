use deskcat_core::*;

#[test]
fn connection_preserves_all_eye_shapes_and_ends_after_the_shock() {
    for motion in [
        LinkMotion::Searching,
        LinkMotion::Paired,
        LinkMotion::Returning,
    ] {
        let mut images = std::collections::HashSet::new();
        for eyes in Eyes::ALL {
            let mut cat = Cat::new(7);
            cat.set_eyes(eyes);
            cat.link(motion, 0);
            let mut pixels = vec![0; WIDTH * HEIGHT * 2];
            cat.frame(0).render(0, &mut pixels);
            assert!(images.insert(pixels), "{motion:?} replaced {eyes:?}");
            if motion != LinkMotion::Searching {
                let mut idle = Cat::new(7);
                idle.set_eyes(eyes);
                assert_eq!(cat.frame(560), idle.frame(560));
            }
        }
    }
}

#[test]
fn music_wins_over_agent_until_silence() {
    for spectrum in [true, false] {
        let mut both = Cat::new(7);
        let mut music = Cat::new(7);
        let mut work = Cat::new(7);
        for cat in [&mut music, &mut both] {
            if spectrum {
                cat.spectrum([13, 6, 2, 9, 4, 1, 7], 0)
            } else {
                cat.beat(80, 60, 0)
            }
        }
        for cat in [&mut work, &mut both] {
            cat.agent(Agent::Claude, Signal::Start, 40);
        }
        assert_eq!(both.frame(100), music.frame(100));
        assert_eq!(both.frame(550), work.frame(550));
    }
}

#[test]
fn agent_keeps_chosen_eye_color() {
    for a in Agent::ALL {
        let mut cat = Cat::new(7);
        cat.set_color([255, 0, 0]);
        cat.agent(a, Signal::Start, 0);
        let mut pixels = vec![0; WIDTH * HEIGHT * 2];
        cat.frame(200).render(0, &mut pixels);
        assert!(pixels.chunks_exact(2).any(|c| c == [248, 0]));
    }
}

#[test]
fn both_connections_spark_then_settle() {
    for link in [LinkMotion::Paired, LinkMotion::Returning] {
        let mut cat = Cat::new(1);
        cat.link(link, 0);
        let mut pixels = vec![0; WIDTH * HEIGHT * 2];
        cat.frame(80).render(0, &mut pixels);
        assert!(
            pixels
                .chunks_exact(2)
                .filter(|c| *c == [0xff, 0xac])
                .count()
                > 40
        );
        assert_ne!(cat.frame(80), cat.frame(160));
        assert_eq!(cat.frame(1800), Cat::new(1).frame(1800));
    }
}

#[test]
fn spectrum_has_mirrored_bars_and_respects_sleep_and_silence() {
    let Some(Request::Spectrum(bands)) = Request::parse(b"eq f0a7c31") else {
        panic!("missing spectrum")
    };
    assert_eq!(bands, [15, 0, 10, 7, 12, 3, 1]);
    for bad in ["eq 123456", "eq 12345678", "eq 123456x"] {
        assert!(Request::parse(bad.as_bytes()).is_none());
    }
    let mut cat = Cat::new(1);
    cat.set_offset(0);
    cat.set_color([255, 0, 0]);
    cat.spectrum(bands, 0);
    let mut rgb = vec![0; WIDTH * HEIGHT * 2];
    cat.frame(80).render(0, &mut rgb);
    let lit = |x: usize, y: usize| rgb[2 * (y * WIDTH + x)] > 0;
    for y in 0..HEIGHT {
        for x in 1..WIDTH / 2 {
            assert_eq!(lit(x, y), lit(WIDTH - x, y));
        }
    }
    assert_eq!(
        (1..WIDTH)
            .filter(|&x| lit(x, 120) && !lit(x - 1, 120))
            .count(),
        14
    );
    assert!(rgb.chunks_exact(2).all(|c| c[1] == 0));
    let mut normal = Cat::new(1);
    normal.set_offset(0);
    normal.set_color([255, 0, 0]);
    assert_eq!(cat.frame(700), normal.frame(700));
    cat.spectrum(bands, 800);
    cat.react(Command::Sleep, 820);
    cat.frame(880).render(0, &mut rgb);
    assert!(rgb.iter().all(|v| *v == 0));
}

#[test]
fn motion_commands_animate_and_return_to_idle() {
    for name in [
        "bounce", "dance", "nod", "shake", "peek", "curious", "shy", "love", "stars", "sleepy",
        "sad", "laugh",
    ] {
        let Some(Request::Face(cmd)) = Request::parse(name.as_bytes()) else {
            panic!("missing {name}")
        };
        assert_eq!(cmd.name(), name);
        let mut cat = Cat::new(42);
        cat.react(cmd, 0);
        let mut frames = Vec::new();
        for t in (0..2200).step_by(100) {
            let mut pixels = vec![0; WIDTH * HEIGHT * 2];
            cat.frame(t).render(0, &mut pixels);
            assert!(pixels.iter().any(|b| *b != 0));
            if !frames.contains(&pixels) {
                frames.push(pixels);
            }
        }
        assert!(frames.len() >= 5, "{name}");
        assert_eq!(cat.state(4000), Command::Idle);
    }
}

#[test]
fn lock_preserves_manual_sleep_and_battery_estimates_are_bounded() {
    let mut c = Cat::new(2);
    c.react(Command::Sleep, 1);
    c.screen_lock(true);
    c.screen_lock(false);
    assert_eq!(c.state(100), Command::Sleep);
    assert_eq!(battery_percent(0), None);
    assert_eq!(battery_percent(3800), Some(45));
    assert_eq!(battery_percent(4200), Some(100));
    assert_eq!(battery_percent(4800), None);
}

#[test]
fn transient_signals_do_not_override_sleep_or_touch() {
    let mut cat = Cat::new(42);
    let idle = cat.frame(0);
    assert_eq!(Request::parse(b"beat 101 0"), None);
    assert_eq!(Request::parse(b"beat 70 90"), Some(Request::Beat(70, 90)));
    cat.beat(70, 90, 0);
    assert_ne!(cat.frame(90), idle);
    assert_eq!(cat.frame(700), Cat::new(42).frame(700));
    cat.agent(Agent::Codex, Signal::Start, 800);
    assert_ne!(cat.frame(900), Cat::new(42).frame(900));
    cat.react(Command::Wink, 920);
    let mut touched = Cat::new(42);
    touched.react(Command::Wink, 920);
    assert_eq!(cat.frame(1000), touched.frame(1000));
    cat.react(Command::Sleep, 1100);
    cat.link(LinkMotion::Searching, 1200);
    cat.beat(99, 100, 1200);
    touched.react(Command::Sleep, 1100);
    assert_eq!(cat.frame(1300), touched.frame(1300));
}

#[test]
fn pairing_moves_and_clears_after_failure() {
    let mut cat = Cat::new(1);
    cat.link(LinkMotion::Searching, 0);
    assert_ne!(cat.frame(50), cat.frame(600));
    cat.link(LinkMotion::Failed, 700);
    assert_eq!(cat.frame(2300), Cat::new(1).frame(2300));
    assert_eq!(
        Request::parse(b"agent opencode start"),
        Some(Request::Agent(Agent::OpenCode, Signal::Start))
    );
    assert!(Request::parse(b"agent codex unknown").is_none());
}
