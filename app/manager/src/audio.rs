unsafe extern "C" {
    fn deskcat_start() -> i32;
    fn deskcat_stop();
    fn deskcat_levels() -> u32;
    fn deskcat_bands(values: *mut u32);
    fn deskcat_receiving() -> bool;
    fn deskcat_watch_lock();
    fn deskcat_locked() -> bool;
}

pub fn watch_lock() {
    unsafe { deskcat_watch_lock() }
}
pub fn locked() -> bool {
    unsafe { deskcat_locked() }
}

pub struct Capture {
    last: std::time::Instant,
    pub received: bool,
}
impl Capture {
    pub fn start() -> Result<Self, String> {
        match unsafe { deskcat_start() } {
            0 => Ok(Self {
                last: std::time::Instant::now(),
                received: false,
            }),
            -1 => Err("음악 반응에는 macOS 14.2 이상이 필요합니다.".into()),
            code => Err(format!(
                "시스템 오디오를 열지 못했습니다 ({code}). 시스템 설정 → 개인정보 보호 및 보안 → 화면 및 시스템 오디오 녹음에서 DeskCat을 허용하세요."
            )),
        }
    }
    pub fn stalled(&mut self) -> bool {
        if unsafe { deskcat_receiving() } {
            self.last = std::time::Instant::now();
            self.received = true;
        }
        self.last.elapsed().as_secs() >= 8
    }
    pub fn levels(&self, sensitivity: u32, strength: u32) -> (u8, u8, [u8; 7]) {
        let raw = unsafe { deskcat_levels() };
        let mut bands = [0; 7];
        unsafe { deskcat_bands(bands.as_mut_ptr()) };
        let scale = |v: u32| {
            if v < 6 {
                0
            } else {
                let level = (v as f32 * 10.).sqrt() * sensitivity as f32 / 60.;
                (level.min(100.) * strength as f32 / 100.).round() as u8
            }
        };
        (
            scale(raw >> 16),
            scale(raw & 65535),
            bands.map(|v| ((u16::from(scale(v)) * 15 + 50) / 100) as u8),
        )
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        unsafe { deskcat_stop() }
    }
}
