use deskcat_core::{Agent, Cat, Command, Eyes, HEIGHT, LinkMotion, Signal, WIDTH};
use gif::{Encoder, Frame, Repeat};
use std::fs::File;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let demo = std::env::args().any(|s| s == "--reactions");
    let docs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs");
    let mut enc = Encoder::new(
        File::create(docs.join(if demo { "reactions.gif" } else { "eyes.gif" }))?,
        WIDTH as u16,
        HEIGHT as u16,
        &[],
    )?;
    enc.set_repeat(Repeat::Infinite)?;
    let mut cat = Cat::new(42);
    let mut raw = vec![0; WIDTH * HEIGHT * 2];
    let mut rgb = vec![0; WIDTH * HEIGHT * 3];
    for t in (0..if demo { 13600 } else { 26400 }).step_by(40) {
        if demo {
            match t {
                0 => cat.link(LinkMotion::Searching, t),
                2200 => cat.link(LinkMotion::Paired, t),
                4000..=7100 if t % 80 == 0 => cat.spectrum(
                    std::array::from_fn(|i| {
                        let phase = (t / 80 + i as u64 * 2) % (6 + i as u64);
                        (15 - ((phase * 14) / (6 + i as u64)) as u8).max(2)
                    }),
                    t,
                ),
                7400 => cat.agent(Agent::Claude, Signal::Start, t),
                9400 => cat.agent(Agent::OpenCode, Signal::Ask, t),
                11400 => cat.agent(Agent::Codex, Signal::Done, t),
                _ => {}
            }
        } else {
            match t {
                2200 => cat.set_eyes(Eyes::Round),
                3000 => cat.react(Command::Look(92, -40), t),
                3400 => cat.react(Command::Happy, t),
                5400 => cat.set_eyes(Eyes::Square),
                5800 => cat.react(Command::Wink, t),
                6800 => cat.set_eyes(Eyes::Cat),
                7200 => cat.react(Command::Surprise, t),
                8800 => cat.set_eyes(Eyes::Pixel),
                10400 => cat.react(Command::Sleep, t),
                11000 => cat.react(Command::Wake, t),
                11400 => cat.react(Command::Dizzy, t),
                13600 => {
                    cat.set_eyes(Eyes::Heart);
                    cat.set_color([255, 82, 126]);
                }
                14800 => {
                    cat.set_eyes(Eyes::Star);
                    cat.set_color([255, 206, 64]);
                }
                16000 => {
                    cat.set_eyes(Eyes::Diamond);
                    cat.set_color([91, 134, 255]);
                }
                17200 => {
                    cat.set_eyes(Eyes::Moon);
                    cat.set_color([162, 131, 255]);
                }
                18400 => {
                    cat.set_eyes(Eyes::Wide);
                    cat.set_color([81, 232, 173]);
                }
                19600 => {
                    cat.set_eyes(Eyes::Round);
                    cat.set_color(deskcat_core::DEFAULT_COLOR);
                    cat.react(Command::Beg, t);
                }
                _ => {}
            }
        }
        cat.frame(t).render(0, &mut raw);
        for (p, out) in raw
            .as_chunks::<2>()
            .0
            .iter()
            .zip(rgb.as_chunks_mut::<3>().0)
        {
            let c = u16::from_be_bytes([p[0], p[1]]);
            out.copy_from_slice(&[
                ((c >> 11) * 255 / 31) as u8,
                (((c >> 5) & 63) * 255 / 63) as u8,
                ((c & 31) * 255 / 31) as u8,
            ]);
        }
        let mut frame = Frame::from_rgb_speed(WIDTH as u16, HEIGHT as u16, &rgb, 10);
        frame.delay = 4;
        enc.write_frame(&frame)?;
    }
    Ok(())
}
