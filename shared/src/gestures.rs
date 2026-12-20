use crate::{Eyes, Pose};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Bounce,
    Dance,
    Nod,
    Shake,
    Peek,
    Curious,
    Shy,
    Love,
    Stars,
    Sleepy,
    Sad,
    Laugh,
}

impl Gesture {
    pub const ALL: [Self; 12] = [
        Self::Bounce,
        Self::Dance,
        Self::Nod,
        Self::Shake,
        Self::Peek,
        Self::Curious,
        Self::Shy,
        Self::Love,
        Self::Stars,
        Self::Sleepy,
        Self::Sad,
        Self::Laugh,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Bounce => "bounce",
            Self::Dance => "dance",
            Self::Nod => "nod",
            Self::Shake => "shake",
            Self::Peek => "peek",
            Self::Curious => "curious",
            Self::Shy => "shy",
            Self::Love => "love",
            Self::Stars => "stars",
            Self::Sleepy => "sleepy",
            Self::Sad => "sad",
            Self::Laugh => "laugh",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Bounce => "통통",
            Self::Dance => "댄스",
            Self::Nod => "끄덕끄덕",
            Self::Shake => "도리도리",
            Self::Peek => "빼꼼",
            Self::Curious => "갸우뚱",
            Self::Shy => "수줍음",
            Self::Love => "두근두근",
            Self::Stars => "반짝반짝",
            Self::Sleepy => "꾸벅꾸벅",
            Self::Sad => "시무룩",
            Self::Laugh => "깔깔",
        }
    }
    pub(crate) fn apply(self, p: &mut Pose, age: u64, strength: i32) {
        let wave = |period: i32| {
            ((age as i32 % period - period / 2).abs() * 400 / period - 100) * strength / 100
        };
        let pulse = |period| (wave(period) + strength) / 2;
        p.x = 0;
        p.y = 0;
        match self {
            Self::Bounce => {
                let v = pulse(620);
                p.y = v * v / 250 - 22;
                p.left = 52 - v * v / 330;
                p.right = p.left;
                p.width = 22 + v / 9;
            }
            Self::Dance => {
                p.x = wave(800) / 3;
                p.y = wave(400) / 6;
                p.left = 32 + wave(800) / 7;
                p.right = 32 - wave(800) / 7;
                p.blush = strength;
            }
            Self::Nod => {
                p.y = wave(630) / 4;
                p.left = 46 - pulse(630) / 3;
                p.right = p.left;
            }
            Self::Shake => {
                p.x = wave(450) / 3;
                p.left = 26;
                p.right = 26;
                p.curve = -6;
            }
            Self::Peek => {
                p.x = wave(2400) / 3;
                p.left = 5 + pulse(2400) * 2 / 5;
                p.right = 5 + (100 - pulse(2400)) * 2 / 5;
            }
            Self::Curious => {
                p.eyes = Eyes::Round;
                p.x = wave(1800) / 5;
                p.y = -10;
                p.left = 42 + wave(1800) / 5;
                p.right = 42 - wave(1800) / 5;
            }
            Self::Shy => {
                p.x = wave(1900) / 4;
                p.y = 14;
                p.left = 11 + pulse(950) / 6;
                p.right = p.left;
                p.blush = strength;
            }
            Self::Love => {
                p.eyes = Eyes::Heart;
                p.blush = strength;
                p.size = (p.size * (90 + pulse(550) / 3) / 100).min(140);
            }
            Self::Stars => {
                p.eyes = Eyes::Star;
                p.sparkle = pulse(600);
                p.y = wave(900) / 8;
                p.width = 19 + pulse(600) / 9;
            }
            Self::Sleepy => {
                let v = pulse(1400);
                p.left = 4 + v * 2 / 5;
                p.right = p.left;
                p.y = 20 - v / 4;
            }
            Self::Sad => {
                p.curve = -16;
                p.left = 8 + pulse(1100) / 8;
                p.right = p.left;
                p.y = 15;
                p.x = wave(2100) / 8;
            }
            Self::Laugh => {
                p.curve = 22;
                p.left = 6;
                p.right = 6;
                p.y = wave(310) / 9;
                p.width = 29;
                p.blush = strength;
            }
        }
    }
}
