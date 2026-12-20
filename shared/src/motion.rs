#[derive(Default)]
pub struct Shake {
    previous: Option<(u64, [i16; 3])>,
    peak: Option<(usize, i32, u64)>,
    reversals: u8,
    cooldown: u64,
}

impl Shake {
    /// QMI8658C, ±4 g: 8192 counts/g. Compare samples to reject steady gravity.
    pub fn sample(&mut self, now: u64, xyz: [i16; 3]) -> bool {
        let Some((last, old)) = self.previous.replace((now, xyz)) else {
            return false;
        };
        if now.saturating_sub(last) > 160 || now < self.cooldown {
            self.peak = None;
            self.reversals = 0;
            return false;
        }
        let (axis, delta) = (0..3)
            .map(|i| (i, i32::from(xyz[i]) - i32::from(old[i])))
            .max_by_key(|(_, d)| d.abs())
            .unwrap();
        if delta.abs() < 3600 {
            return false;
        }
        if let Some((a, d, t)) = self.peak
            && now.saturating_sub(t) <= 330
            && a == axis
        {
            if d.signum() == delta.signum() || now.saturating_sub(t) < 55 {
                return false;
            }
            self.reversals += 1;
        } else {
            self.reversals = 0;
        }
        self.peak = Some((axis, delta, now));
        if self.reversals < 2 {
            return false;
        }
        self.cooldown = now + 2600;
        self.peak = None;
        self.reversals = 0;
        true
    }
}
