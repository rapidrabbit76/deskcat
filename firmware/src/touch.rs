use esp_idf_svc::{
    hal::{
        delay::{FreeRtos, TickType},
        gpio::{Input, InputPin, InterruptType, Output, OutputPin, PinDriver, Pull},
        i2c::I2cDriver,
    },
    sys::EspError,
};
use std::sync::atomic::{AtomicBool, Ordering};

static READY: AtomicBool = AtomicBool::new(false);
const ADDRESS: u8 = 0x15;

pub struct Sensor {
    irq: PinDriver<'static, Input>,
    _reset: PinDriver<'static, Output>,
}

impl Sensor {
    pub fn new(
        bus: &mut I2cDriver<'_>,
        rst: impl OutputPin + 'static,
        int: impl InputPin + 'static,
    ) -> Result<Self, EspError> {
        let mut reset = PinDriver::output(rst)?;
        reset.set_low()?;
        FreeRtos::delay_ms(20);
        reset.set_high()?;
        FreeRtos::delay_ms(80);
        bus.write(ADDRESS, &[0xfa, 0x40], TickType::new_millis(25).ticks())?;
        let mut irq = PinDriver::input(int, Pull::Up)?;
        irq.set_interrupt_type(InterruptType::NegEdge)?;
        // The ISR only sets a static flag; all bus operations run in the foreground.
        unsafe {
            irq.subscribe(|| READY.store(true, Ordering::Relaxed))?;
        }
        irq.enable_interrupt()?;
        Ok(Self { irq, _reset: reset })
    }

    pub fn read(&mut self, bus: &mut I2cDriver<'_>) -> Option<(u16, u16)> {
        if !READY.swap(false, Ordering::Relaxed) {
            return None;
        }
        let mut data = [0; 5];
        let result = bus.write_read(ADDRESS, &[2], &mut data, TickType::new_millis(10).ticks());
        self.irq.enable_interrupt().ok()?;
        result.ok()?;
        deskcat_core::touch_position(&data, super::FLIP)
    }
}
