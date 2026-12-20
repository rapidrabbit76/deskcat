mod gestures;
mod motion;
pub use gestures::Gesture;
mod reactions;
mod render;
pub use motion::Shake;
pub use reactions::{Agent, LinkMotion, Signal, TELEMETRY, battery_percent};
pub use render::{HEIGHT, WIDTH};

pub const SERVICE: &str = "13e8c610-35dd-45c2-981f-52be8f844c70";
pub const CONTROL: &str = "13e8c611-35dd-45c2-981f-52be8f844c70";
pub const STATUS: &str = "13e8c612-35dd-45c2-981f-52be8f844c70";
pub const SETTINGS: &str = "13e8c613-35dd-45c2-981f-52be8f844c70";
pub const DEFAULT_COLOR: [u8; 3] = [56, 228, 255];

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub enum Eyes {
    #[default]
    Oval,
    Round,
    Square,
    Cat,
    Pixel,
    Heart,
    Star,
    Diamond,
    Moon,
    Wide,
}
impl Eyes {
    pub const ALL: [Self; 10] = [
        Self::Oval,
        Self::Round,
        Self::Square,
        Self::Cat,
        Self::Pixel,
        Self::Heart,
        Self::Star,
        Self::Diamond,
        Self::Moon,
        Self::Wide,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Oval => "oval",
            Self::Round => "round",
            Self::Square => "square",
            Self::Cat => "cat",
            Self::Pixel => "pixel",
            Self::Heart => "heart",
            Self::Star => "star",
            Self::Diamond => "diamond",
            Self::Moon => "moon",
            Self::Wide => "wide",
        }
    }
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

#[derive(Default)]
pub struct BootButton {
    start: Option<u64>,
    fired: bool,
}
impl BootButton {
    pub fn sample(&mut self, now: u64, down: bool, current: Eyes) -> Option<Request> {
        if down {
            let start = *self.start.get_or_insert(now);
            if !self.fired && now.saturating_sub(start) >= 1000 {
                self.fired = true;
                return Some(Request::Eyes(current.next()));
            }
            return None;
        }
        let elapsed = now.saturating_sub(self.start.take()?);
        if std::mem::take(&mut self.fired) || elapsed < 25 {
            None
        } else if elapsed >= 1000 {
            Some(Request::Eyes(current.next()))
        } else {
            Some(Request::Face(Command::Wink))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Personal {
    pub size: u8,
    pub minutes: u8,
}
impl Default for Personal {
    fn default() -> Self {
        Self {
            size: 100,
            minutes: 10,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub personal: Option<Personal>,
    pub color: Option<[u8; 3]>,
    pub eyes: Eyes,
    pub light: u8,
    pub offset: i8,
    pub asleep: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            personal: Some(Personal::default()),
            color: Some(DEFAULT_COLOR),
            eyes: Eyes::Oval,
            light: 35,
            offset: 11,
            asleep: false,
        }
    }
}
impl Settings {
    pub fn bytes(self) -> [u8; 10] {
        let [r, g, b] = self.color.unwrap_or(DEFAULT_COLOR);
        let personal = self.personal.unwrap_or_default();
        [
            3,
            self.eyes as u8,
            self.light,
            self.offset as u8,
            self.asleep as u8,
            r,
            g,
            b,
            personal.size,
            personal.minutes,
        ]
    }
    pub fn decode(data: &[u8]) -> Option<Self> {
        let (color, personal) = match data {
            [1, 0..=4, _, _, _] => (None, None),
            &[2, 0..=4, _, _, _, r, g, b] => (Some([r, g, b]), None),
            &[3, _, _, _, _, r, g, b, size @ 60..=140, minutes @ 0..=120] => {
                (Some([r, g, b]), Some(Personal { size, minutes }))
            }
            _ => return None,
        };
        let &[_, idx, light, offset, sleep @ 0..=1, ..] = data else {
            return None;
        };
        let offset = offset as i8;
        if !(1..=100).contains(&light) || !(-20..=20).contains(&offset) {
            return None;
        }
        Some(Self {
            personal,
            color,
            eyes: *Eyes::ALL.get(idx as usize)?,
            light,
            offset,
            asleep: sleep == 1,
        })
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Request {
    Beat(u8, u8),
    Spectrum([u8; 7]),
    Agent(Agent, Signal),
    ScreenLock(bool),
    Size { percent: u8, save: bool },
    Attention(u8),
    Color { rgb: [u8; 3], save: bool },
    Eyes(Eyes),
    Face(Command),
    Brightness(u8),
    Offset(i8),
    Status,
}

impl Request {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 20 || !bytes.is_ascii() {
            return None;
        }
        let s = std::str::from_utf8(bytes)
            .ok()?
            .trim_end_matches(['\r', '\n']);
        if s.contains(['\r', '\n']) {
            return None;
        }
        if s == "status" {
            return Some(Self::Status);
        }
        if let Some(values) = s.strip_prefix("eq ") {
            let mut bands = [0; 7];
            if values.len() != bands.len() {
                return None;
            }
            for (level, ch) in bands.iter_mut().zip(values.chars()) {
                *level = ch.to_digit(16)? as u8;
            }
            return Some(Self::Spectrum(bands));
        }
        if let Some(values) = s.strip_prefix("beat ") {
            let (a, b) = values.split_once(' ')?;
            let level = |v: &str| v.parse::<u8>().ok().filter(|v| *v <= 100);
            return Some(Self::Beat(level(a)?, level(b)?));
        }
        if let Some(values) = s.strip_prefix("agent ") {
            let (a, b) = values.split_once(' ')?;
            return Some(Self::Agent(Agent::parse(a)?, Signal::parse(b)?));
        }
        if s == "lock" || s == "unlock" {
            return Some(Self::ScreenLock(s == "lock"));
        }
        if let Some(n) = s.strip_prefix("size ").or_else(|| s.strip_prefix("scale ")) {
            let percent = n.parse().ok()?;
            return (60..=140).contains(&percent).then_some(Self::Size {
                percent,
                save: s.starts_with("size "),
            });
        }
        if let Some(n) = s.strip_prefix("attention ") {
            return n.parse().ok().filter(|&n| n <= 120).map(Self::Attention);
        }
        if let Some(values) = s.strip_prefix("rgb ").or_else(|| s.strip_prefix("tint ")) {
            let mut words = values.split_ascii_whitespace();
            let rgb = [
                words.next()?.parse().ok()?,
                words.next()?.parse().ok()?,
                words.next()?.parse().ok()?,
            ];
            return words.next().is_none().then_some(Self::Color {
                rgb,
                save: s.starts_with("rgb "),
            });
        }
        if let Some(style) = s.strip_prefix("eyes ") {
            return Eyes::ALL
                .into_iter()
                .find(|e| e.name() == style)
                .map(Self::Eyes);
        }
        if let Some(n) = s.strip_prefix("light ") {
            return n
                .parse()
                .ok()
                .filter(|x| (1..=100).contains(x))
                .map(Self::Brightness);
        }
        if let Some(n) = s.strip_prefix("offset ") {
            return n
                .parse()
                .ok()
                .filter(|x| (-20..=20).contains(x))
                .map(Self::Offset);
        }
        Command::parse(s.as_bytes()).map(Self::Face)
    }
}

#[derive(Default)]
pub struct Lines {
    bytes: [u8; 20],
    len: usize,
}
impl Lines {
    pub fn push(&mut self, b: u8) -> Option<Option<Request>> {
        if b == 0x02 {
            self.len = 0;
            return None;
        }
        if b == b'\n' || b == b'\r' {
            let n = std::mem::take(&mut self.len);
            return (n != 0).then(|| self.bytes.get(..n).and_then(Request::parse));
        }
        if let Some(slot) = self.bytes.get_mut(self.len) {
            *slot = b;
        }
        self.len = self.len.saturating_add(1);
        None
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Command {
    Gesture(Gesture),
    Beg,
    Dizzy,
    Happy,
    Surprise,
    Sleep,
    Wake,
    Wink,
    Idle,
    Look(i8, i8),
}

impl Command {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 20 || !bytes.is_ascii() {
            return None;
        }
        let mut words = std::str::from_utf8(bytes).ok()?.split_ascii_whitespace();
        let axis = |s: &str| s.parse::<i8>().ok().filter(|v| (-100..=100).contains(v));
        let command = match words.next()? {
            "dizzy" => Self::Dizzy,
            "beg" => Self::Beg,
            "happy" => Self::Happy,
            "surprise" => Self::Surprise,
            "sleep" => Self::Sleep,
            "wake" => Self::Wake,
            "wink" => Self::Wink,
            "idle" => Self::Idle,
            "look" => Self::Look(axis(words.next()?)?, axis(words.next()?)?),
            name => Self::Gesture(Gesture::ALL.into_iter().find(|g| g.name() == name)?),
        };
        words.next().is_none().then_some(command)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Dizzy => "dizzy",
            Self::Beg => "beg",
            Self::Happy => "happy",
            Self::Surprise => "surprise",
            Self::Sleep => "sleep",
            Self::Wake => "wake",
            Self::Wink => "wink",
            Self::Idle => "idle",
            Self::Look(..) => "look",
            Self::Gesture(g) => g.name(),
        }
    }

    fn duration(self) -> u64 {
        match self {
            Self::Dizzy => 2000,
            Self::Beg => 6000,
            Self::Happy => 2200,
            Self::Surprise => 1300,
            Self::Sleep | Self::Wake => 0,
            Self::Wink => 850,
            Self::Look(..) => 1500,
            Self::Idle => 0,
            Self::Gesture(_) => 2600,
        }
    }
}

pub fn touch_position(packet: &[u8; 5], flipped: bool) -> Option<(u16, u16)> {
    let [n, xh, xl, yh, yl] = *packet;
    let x = u16::from_be_bytes([xh & 15, xl]);
    let y = u16::from_be_bytes([yh & 15, yl]);
    if n != 1 || xh >> 6 == 1 || x >= 240 || y >= 280 {
        return None;
    }
    Some(if flipped { (279 - y, x) } else { (y, 239 - x) })
}

pub fn gesture(held_ms: u64) -> Command {
    if held_ms >= 850 {
        Command::Surprise
    } else {
        Command::Happy
    }
}

#[derive(Default)]
pub struct Touch {
    contact: Option<(u64, u64)>,
}

impl Touch {
    pub fn update(&mut self, now: u64, point: Option<(u16, u16)>) -> Option<Command> {
        if let Some((x, y)) = point {
            let start = self
                .contact
                .filter(|&(_, last)| now.saturating_sub(last) < 130)
                .map_or(now, |(start, _)| start);
            self.contact = Some((start, now));
            return Some(Command::Look(
                (x as i32 * 200 / 279 - 100) as i8,
                (y as i32 * 200 / 239 - 100) as i8,
            ));
        }
        let (start, last) = self.contact?;
        if now.saturating_sub(last) < 130 {
            return None;
        }
        self.contact = None;
        Some(gesture(last - start))
    }
}

pub struct Cat {
    effects: reactions::Effects,
    size: u8,
    minutes: u8,
    next_beg: Option<u64>,
    color: [u8; 3],
    eyes: Eyes,
    offset: i32,
    rng: u32,
    next_blink: u64,
    next_look: u64,
    gaze: (i32, i32),
    previous: (i32, i32),
    looked_at: u64,
    reaction: Command,
    started: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pose {
    shock: Option<u8>,
    spectrum: Option<[u8; 7]>,
    size: i32,
    spin: Option<u8>,
    color: [u8; 3],
    eyes: Eyes,
    x: i32,
    y: i32,
    width: i32,
    left: i32,
    right: i32,
    curve: i32,
    blush: i32,
    sparkle: i32,
}

impl Cat {
    pub fn set_size(&mut self, size: u8) {
        self.size = size.clamp(60, 140);
    }
    pub fn set_attention(&mut self, minutes: u8, now: u64) {
        self.minutes = minutes.min(120);
        if self.minutes == 0 && self.reaction == Command::Beg {
            self.reaction = Command::Idle;
        }
        self.interacted(now);
    }
    pub fn interacted(&mut self, now: u64) {
        let wait = u32::from(self.minutes) * 60_000;
        self.next_beg = (wait != 0).then(|| now + u64::from(wait + self.random(wait / 2 + 1)));
    }
    pub fn tick(&mut self, now: u64) {
        if self.state(now) == Command::Idle && self.next_beg.is_some_and(|t| t <= now) {
            self.react(Command::Beg, now);
        }
    }
    pub fn new(seed: u32) -> Self {
        Self {
            effects: Default::default(),
            size: 100,
            minutes: 0,
            next_beg: None,
            color: DEFAULT_COLOR,
            eyes: Eyes::Oval,
            // 1.273 mm from the glass centre, 280 pixels across 32.634 mm.
            offset: 11,
            rng: seed.max(1),
            next_blink: 2300,
            next_look: 1200,
            gaze: (0, 0),
            previous: (0, 0),
            looked_at: 0,
            reaction: Command::Idle,
            started: 0,
        }
    }

    fn random(&mut self, n: u32) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x % n
    }

    pub fn set_offset(&mut self, x: i8) {
        self.offset = i32::from(x.clamp(-20, 20));
    }

    pub fn set_eyes(&mut self, eyes: Eyes) {
        self.eyes = eyes;
    }
    pub fn set_color(&mut self, color: [u8; 3]) {
        self.color = color;
    }

    pub fn react(&mut self, command: Command, now: u64) {
        self.reaction = match command {
            Command::Wake => Command::Idle,
            _ if self.reaction == Command::Sleep => return,
            Command::Look(..) if self.state(now) == Command::Beg => Command::Happy,
            _ => command,
        };
        self.started = now;
        self.interacted(now);
    }

    pub fn state(&self, now: u64) -> Command {
        if self.reaction == Command::Sleep
            || now.saturating_sub(self.started) < self.reaction.duration()
        {
            self.reaction
        } else {
            Command::Idle
        }
    }

    pub fn frame(&mut self, now: u64) -> Pose {
        if now >= self.next_look {
            self.previous = self.gaze;
            self.gaze = if self.random(3) == 0 {
                (0, 0)
            } else {
                (self.random(57) as i32 - 28, self.random(31) as i32 - 15)
            };
            self.looked_at = now;
            self.next_look = now + 900 + self.random(2600) as u64;
        }
        if now >= self.next_blink {
            self.next_blink = now + 2400 + self.random(3500) as u64;
        }
        let t = (now - self.looked_at).min(180) as i32;
        let ease = t * t * (540 - 2 * t) / 58320;
        let mix = |a, b| a + (b - a) * ease / 100;
        let breath = (((now % 3600) as i32 - 1800).abs() - 900) / 300;
        let mut p = Pose {
            shock: None,
            spectrum: None,
            size: i32::from(self.size),
            spin: None,
            color: self.color,
            eyes: self.eyes,
            x: mix(self.previous.0, self.gaze.0),
            y: mix(self.previous.1, self.gaze.1) + breath,
            width: 24,
            left: 46,
            right: 46,
            curve: 0,
            blush: 0,
            sparkle: 0,
        };
        let cmd = self.state(now);
        let age = now.saturating_sub(self.started);
        let strength = age.min(cmd.duration().saturating_sub(age)).min(140) as i32 * 100 / 140;
        match cmd {
            Command::Gesture(g) => g.apply(&mut p, age, strength),
            Command::Beg => {
                let beat = age % 3000;
                let lift = (beat.min(2300u64.saturating_sub(beat)).min(380) * 100 / 380) as i32;
                p.x = if age < 3000 { -7 } else { 7 };
                p.y = -lift * 22 / 100;
                p.size = p.size * (100 + lift / 4) / 100;
                p.sparkle = lift;
                p.blush = lift * 3 / 4;
                if (950..1150).contains(&beat) {
                    p.left = 5 + 41 * (beat as i32 - 1050).abs() / 100;
                    p.right = p.left;
                }
            }
            Command::Dizzy => {
                p.spin = Some(((age * 32 / 500) % 32) as u8);
                p.x = 0;
                p.y = 0;
            }
            Command::Idle | Command::Wake => {
                let until = (self.next_blink - now).min(220) as i32;
                let h = 4 + 42 * (until - 110).abs() / 110;
                p.left = h;
                p.right = h;
            }
            Command::Look(x, y) => {
                p.x = i32::from(x) * 34 / 100;
                p.y = i32::from(y) * 22 / 100;
            }
            Command::Happy => {
                p.left -= 40 * strength / 100;
                p.right = p.left;
                p.curve = 22 * strength / 100;
                p.width += strength / 20;
                p.blush = strength;
                p.y -= strength / 14;
            }
            Command::Wink => {
                p.left -= 41 * strength / 100;
                p.blush = strength;
            }
            Command::Surprise => {
                p.width += strength / 9;
                p.left += strength / 7;
                p.right = p.left;
                p.sparkle = strength;
            }
            Command::Sleep => {
                p.left = 0;
                p.right = 0;
                p.x = 0;
                p.y = 0;
                return p;
            }
        }
        self.effects.apply(&mut p, cmd, now, self.eyes);
        p.x = (p.x + self.offset).clamp(-48, 48);
        if p.sparkle > 0 {
            p.x = p.x.clamp(-30, 30);
        }
        p
    }
}
