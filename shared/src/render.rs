use crate::{Eyes, Pose};

pub const WIDTH: usize = 280;
pub const HEIGHT: usize = 240;

impl Pose {
    /// Whole rows of big-endian RGB565. The panel and preview share these bytes.
    pub fn render(&self, first: usize, pixels: &mut [u8]) {
        pixels.fill(0);
        if self.left == 0 {
            return;
        }
        if let Some(bands) = self.spectrum {
            self.equalizer(first, pixels, bands);
            return;
        }
        if let Some(phase) = self.spin {
            self.spirals(phase, first, pixels);
            return;
        }
        for (dy, row) in pixels
            .as_chunks_mut::<{ WIDTH * 2 }>()
            .0
            .iter_mut()
            .enumerate()
        {
            let y = (first + dy) as i32 - 120 - self.y;
            if let Some(phase) = self.shock {
                let jitter = i32::from(phase % 3) * 4;
                for side in [-1, 1] {
                    let v = y + 42 + side * (jitter - 4);
                    let stroke = match v {
                        -32..=-6 => Some((9 - (v + 32) * 2 / 3, 3)),
                        -5..=0 => Some((0, 11)),
                        1..=30 => Some((10 - v * 2 / 3, 3 - v / 10)),
                        _ => None,
                    };
                    if let Some((x, width)) = stroke {
                        for dx in -width..=width {
                            let col = (140 + side * (119 + x + dx)) as usize;
                            row[col * 2..col * 2 + 2].copy_from_slice(&0xffacu16.to_be_bytes());
                        }
                    }
                }
            }
            for (side, h) in [(-1, self.left), (1, self.right)] {
                let (w, h) = match self.eyes {
                    Eyes::Oval => (self.width, h),
                    Eyes::Round => (self.width + 10, (h * 34 / 46).max(3)),
                    Eyes::Square => (self.width + 3, h * 4 / 5),
                    Eyes::Cat => (self.width + 11, (h * 3 / 4).max(3)),
                    Eyes::Pixel => (self.width + 4, (h * 4 / 5).max(4)),
                    Eyes::Heart | Eyes::Star | Eyes::Diamond | Eyes::Moon => {
                        (self.width + 11, (h * 4 / 5).max(3))
                    }
                    Eyes::Wide => (self.width + 12, (h * 2 / 5).max(3)),
                };
                let w = (w * self.size / 100).min(51);
                let h = (h * self.size / 100).max(2);
                let travel = (85 - w).min(if self.sparkle > 0 { 29 } else { 48 });
                let center = 140 + side * 54 + self.x.clamp(-travel, travel);
                if y.abs() <= h + self.curve.abs() + 1 {
                    let [r, g, b] = self.color;
                    let green = if self.color == crate::DEFAULT_COLOR {
                        g.saturating_add_signed((-y / 3) as i8)
                    } else {
                        g
                    };
                    let color = (u16::from(r >> 3) << 11)
                        | (u16::from(green >> 2) << 5)
                        | u16::from(b >> 3);
                    for x in -w..=w {
                        let bend = self.curve * (2 * x * x - w * w) / (w * w);
                        let v = y - bend;
                        let ellipse =
                            |x: i32, y: i32| x * x * h * h + y * y * w * w <= w * w * h * h;
                        let inside = match self.eyes {
                            Eyes::Oval | Eyes::Round => ellipse(x, v),
                            Eyes::Square => {
                                let r = h.min(10);
                                (x.abs() - w + r).max(0).pow(2) + (v.abs() - h + r).max(0).pow(2)
                                    <= r * r
                            }
                            Eyes::Cat => {
                                let slit = h > 12 && x.abs() < 5 && v.abs() < h * 3 / 4;
                                !slit && v.abs() * w * w <= h * (w * w - x * x)
                            }
                            Eyes::Pixel => ellipse(x.abs() / 7 * 7 + 3, v.abs() / 7 * 7 + 2),
                            Eyes::Diamond => x.abs() * h + v.abs() * w <= w * h,
                            Eyes::Wide => ellipse(x, v),
                            Eyes::Moon => ellipse(x, v) && (h < 7 || !ellipse(x, v + h * 2 / 3)),
                            Eyes::Heart => {
                                let u = x.abs() * 100 / w;
                                let t = v * 100 / h;
                                if t < -35 {
                                    (u - 50).pow(2) * 169 + (t + 35).pow(2) * 100 <= 422500
                                } else {
                                    u * 135 <= (100 - t) * 100
                                }
                            }
                            Eyes::Star => {
                                let u = x.abs() * 100 / w;
                                let t = v * 100 / h;
                                match t {
                                    ..=-31 => u * 70 <= (t + 100) * 24,
                                    -30..=11 => u * 42 <= 100 * 42 - (t + 30) * 62,
                                    12..=85 => {
                                        u * 73 <= 38 * 73 + (t - 12) * 24 && (t - 40) * 62 <= u * 45
                                    }
                                    _ => false,
                                }
                            }
                        };
                        if inside {
                            let i = (center + x) as usize * 2;
                            row[i..i + 2].copy_from_slice(&color.to_be_bytes());
                        }
                    }
                }
                if self.blush > 10 && (38..=51).contains(&y) {
                    for shift in [0, 9, 18] {
                        let x = center + side * (13 + shift) - (y - 44) / 2;
                        let color = (((30 * self.blush / 100) as u16) << 11) | 0x0192;
                        for i in x - 2..=x + 2 {
                            row[2 * i as usize..2 * i as usize + 2]
                                .copy_from_slice(&color.to_be_bytes());
                        }
                    }
                }
                if self.sparkle > 0 {
                    let half = (self.sparkle / 8 - (y + 52).abs()).max(0);
                    let x = center + side * 44;
                    for i in x - half..x + half {
                        row[2 * i as usize..2 * i as usize + 2]
                            .copy_from_slice(&0xffacu16.to_be_bytes());
                    }
                }
            }
        }
    }

    fn equalizer(&self, first: usize, pixels: &mut [u8], bands: [u8; 7]) {
        let step = (self.size * 10 / 100).clamp(7, 12);
        let radius = (step - 3) / 2;
        let center = 140 + self.x.clamp(-20, 20);
        let rows = pixels.as_chunks_mut::<{ WIDTH * 2 }>().0;
        for (index, level) in bands.into_iter().enumerate() {
            let contour = [54, 75, 93, 100, 93, 75, 54][index];
            let h = radius + 2 + (i32::from(level) * contour * self.size / 48000);
            let x = 54 + (index as i32 - 3) * step;
            for (dy, row) in rows.iter_mut().enumerate() {
                let y = ((first + dy) as i32 - 120).abs();
                if y > h {
                    continue;
                }
                let end = (y - h + radius).max(0);
                let light = 155 + u32::from(level) * 70 / 240 + (y * 30 / h) as u32;
                let [r, g, b] = self.color.map(|c| (u32::from(c) * light / 255) as u16);
                let color = ((r >> 3) << 11 | (g >> 2) << 5 | (b >> 3)).to_be_bytes();
                for dx in -radius..=radius {
                    if dx * dx + end * end > radius * radius {
                        continue;
                    }
                    for col in [center - x - dx, center + x + dx] {
                        let off = col as usize * 2;
                        row[off..off + 2].copy_from_slice(&color);
                    }
                }
            }
        }
    }

    fn spirals(&self, phase: u8, first: usize, pixels: &mut [u8]) {
        const SINE: [i32; 32] = [
            0, 20, 38, 56, 71, 83, 92, 98, 100, 98, 92, 83, 71, 56, 38, 20, 0, -20, -38, -56, -71,
            -83, -92, -98, -100, -98, -92, -83, -71, -56, -38, -20,
        ];
        let [r, g, b] = self.color;
        let color = ((u16::from(r >> 3) << 11) | (u16::from(g >> 2) << 5) | u16::from(b >> 3))
            .to_be_bytes();
        let rows = pixels.as_chunks_mut::<{ WIDTH * 2 }>().0;
        for side in [-1, 1] {
            let center = 140 + side * 54 + self.x;
            let mut last = (center, 120);
            for n in 1..=64 {
                let a = (n + phase as usize) % 32;
                let radius = n as i32 * 39;
                let next = (
                    center + side * SINE[(a + 8) % 32] * radius / 6400,
                    120 + SINE[a] * radius / 6400,
                );
                for step in 1..=4 {
                    let x = last.0 + (next.0 - last.0) * step / 4;
                    let y = last.1 + (next.1 - last.1) * step / 4 - first as i32;
                    for (dy, half) in [1, 2, 3, 3, 3, 2, 1].into_iter().enumerate() {
                        if let Some(row) = rows.get_mut((y + dy as i32 - 3) as usize) {
                            for i in x - half..=x + half {
                                row[i as usize * 2..i as usize * 2 + 2].copy_from_slice(&color);
                            }
                        }
                    }
                }
                last = next;
            }
        }
    }
}
