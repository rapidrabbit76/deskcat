use super::{Cat, Command, Eyes, Pose};

pub const TELEMETRY: &str = "13e8c614-35dd-45c2-981f-52be8f844c70";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent {
    Claude,
    OpenCode,
    Codex,
}
impl Agent {
    pub const ALL: [Self; 3] = [Self::Claude, Self::OpenCode, Self::Codex];
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == name)
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::OpenCode => "opencode",
            Self::Codex => "codex",
        }
    }
    pub fn color(self) -> [u8; 3] {
        match self {
            Self::Claude => [255, 140, 75],
            Self::OpenCode => [230, 240, 255],
            Self::Codex => [48, 236, 155],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    Start,
    Tool,
    Ask,
    Done,
    Error,
    Failed,
    Stop,
}
impl Signal {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "start" => Self::Start,
            "tool" => Self::Tool,
            "ask" => Self::Ask,
            "done" => Self::Done,
            "error" => Self::Error,
            "failed" => Self::Failed,
            "stop" => Self::Stop,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkMotion {
    Searching,
    Paired,
    Returning,
    Failed,
    Lost,
}

#[derive(Default, Clone, Debug)]
pub(crate) struct Effects {
    link: Option<(LinkMotion, u64)>,
    agent: Option<(Agent, Signal, u64)>,
    beat: Option<(u8, u8, u64)>,
    spectrum: Option<([u8; 7], [u8; 7], u64)>,
    locked: bool,
}

impl Cat {
    pub fn spectrum(&mut self, levels: [u8; 7], now: u64) {
        let previous = self.effects.bars(now).unwrap_or_default();
        self.effects.spectrum =
            (levels != [0; 7]).then_some((previous, levels.map(|v| v.min(15) * 16), now));
        self.effects.beat = None;
    }
    pub fn beat(&mut self, level: u8, bass: u8, now: u64) {
        self.effects.spectrum = None;
        self.effects.beat = (level != 0 || bass != 0).then_some((level, bass, now));
    }
    pub fn agent(&mut self, agent: Agent, signal: Signal, now: u64) {
        if signal == Signal::Stop {
            if self.effects.agent.is_some_and(|a| a.0 == agent) {
                self.effects.agent = None;
            }
        } else if self.state(now) != Command::Sleep {
            self.effects.agent = Some((agent, signal, now));
            self.interacted(now);
        }
    }
    pub fn link(&mut self, motion: LinkMotion, now: u64) {
        if matches!(motion, LinkMotion::Lost | LinkMotion::Failed) {
            self.effects = Effects::default();
        }
        self.effects.link = Some((motion, now));
    }
    pub fn screen_lock(&mut self, locked: bool) {
        self.effects.locked = locked;
    }
    pub fn screen_locked(&self) -> bool {
        self.effects.locked
    }
}

impl Effects {
    fn bars(&self, now: u64) -> Option<[u8; 7]> {
        let (old, new, start) = self.spectrum?;
        let t = now.saturating_sub(start).min(500) as u32;
        if t >= 500 {
            return None;
        }
        Some(std::array::from_fn(|i| {
            let duration = if new[i] >= old[i] { 60 } else { 150 };
            let mix = t.min(duration);
            let h = (u32::from(old[i]) * (duration - mix) + u32::from(new[i]) * mix) / duration;
            (h * (500 - t).min(350) / 350) as u8
        }))
    }
    pub fn apply(&self, p: &mut Pose, cmd: Command, now: u64, eyes: Eyes) {
        if self.locked {
            p.left = 0;
            p.right = 0;
            return;
        }
        if let Some((motion, start)) = self.link {
            let t = now.saturating_sub(start);
            match motion {
                LinkMotion::Searching if t < 45000 => {
                    p.eyes = eyes;
                    p.spin = None;
                    p.curve = 0;
                    p.width = 24;
                    p.left = 46;
                    p.right = 46;
                    p.x = ((t % 1400) as i32 - 700).abs() / 12 - 29;
                    p.y = -6;
                    p.sparkle = (t % 900) as i32 / 10;
                    return;
                }
                LinkMotion::Paired | LinkMotion::Returning if t < 560 => {
                    let phase = (t / 55) as u8;
                    p.shock = Some(phase);
                    p.spin = None;
                    p.eyes = eyes;
                    p.curve = 0;
                    p.sparkle = 0;
                    p.blush = 0;
                    let sign = if phase % 2 == 0 { 1 } else { -1 };
                    p.x = sign * 7;
                    p.y = -5 - sign * 4;
                    p.width = 24 + sign * 2;
                    p.left = 46 - sign * 5;
                    p.right = 46 + sign * 5;
                    return;
                }
                LinkMotion::Failed if t < 1300 => {
                    p.y = 18;
                    p.left = 7;
                    p.right = 7;
                    p.curve = -16;
                    return;
                }
                LinkMotion::Lost if t < 900 => {
                    p.y = 12;
                    p.left = 32;
                    p.right = 22;
                    return;
                }
                _ => {}
            }
        }
        if cmd != Command::Idle {
            return;
        }
        if let Some(bars) = self.bars(now) {
            p.spectrum = Some(bars);
            p.x = 0;
            p.y = 0;
            return;
        }
        if let Some((_, signal, start)) = self.agent
            && !self
                .beat
                .is_some_and(|(_, _, at)| now.saturating_sub(at) < 400)
        {
            let t = now.saturating_sub(start);
            let work = matches!(signal, Signal::Start | Signal::Tool);
            if t < if work {
                15000
            } else if signal == Signal::Ask {
                6000
            } else {
                2200
            } {
                p.x = 0;
                p.y = 0;
                match signal {
                    Signal::Start | Signal::Tool => {
                        p.y = -9;
                        p.x = ((t % 1600) as i32 - 800).abs() / 24 - 16;
                        p.left = if signal == Signal::Tool && t < 480 {
                            5
                        } else {
                            32
                        };
                        p.right = 32;
                    }
                    Signal::Ask => {
                        p.y = -18;
                        p.width = 30;
                        p.sparkle = 95;
                        p.blush = 60;
                    }
                    Signal::Done => {
                        p.left = 6;
                        p.right = 6;
                        p.curve = 22;
                        p.blush = 90;
                    }
                    Signal::Error | Signal::Failed => p.spin = Some(((t * 32 / 500) % 32) as u8),
                    Signal::Stop => {}
                }
                return;
            }
        }
        if let Some((volume, bass, start)) = self.beat {
            let fade = 400 - now.saturating_sub(start).min(400) as i32;
            if fade > 0 {
                let v = volume as i32 * fade / 400;
                let kick = bass as i32 * fade / 400;
                let sway = (((now % 960) as i32 - 480).abs() - 240) * v / 900;
                p.size = (p.size * (100 + v / 5 + kick / 4) / 100).min(145);
                p.y = (p.y + sway.abs() / 2 - kick / 3).clamp(-27, 24);
                p.x += sway;
                p.width += kick / 10;
                p.left = (p.left - ((100 - v) * v / 150) + kick / 9).clamp(4, 55);
                p.right = p.left;
                if kick > 70 {
                    p.sparkle = kick;
                }
            }
        }
    }
}

pub fn battery_percent(mv: u16) -> Option<u8> {
    let curve = [
        (3000, 0),
        (3500, 5),
        (3700, 20),
        (3800, 45),
        (3900, 65),
        (4050, 85),
        (4200, 100),
        (4250, 100),
    ];
    curve.windows(2).find_map(|w| {
        let ((lo, a), (hi, b)) = (w[0], w[1]);
        (lo..=hi)
            .contains(&mv)
            .then(|| (a + (mv - lo) * (b - a) / (hi - lo)) as u8)
    })
}
