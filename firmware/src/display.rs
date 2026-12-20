use deskcat_core::{HEIGHT, Pose, WIDTH};
use esp_idf_svc::{
    hal::{
        delay::FreeRtos,
        gpio::{AnyInputPin, Output, OutputPin, PinDriver},
        spi::{Dma, SPI2, SpiConfig, SpiDriverConfig, SpiSingleDeviceDriver},
        units::FromValueType,
    },
    sys::EspError,
};

const ROWS: usize = 6;
const BYTES: usize = WIDTH * ROWS * 2;

pub struct Screen {
    spi: SpiSingleDeviceDriver<'static>,
    dc: PinDriver<'static, Output>,
    _reset: PinDriver<'static, Output>,
    strip: Vec<u8>,
}

impl Screen {
    pub fn new(
        spi: SPI2<'static>,
        clock: impl OutputPin + 'static,
        mosi: impl OutputPin + 'static,
        cs: impl OutputPin + 'static,
        dc: impl OutputPin + 'static,
        rst: impl OutputPin + 'static,
    ) -> Result<Self, EspError> {
        let spi = SpiSingleDeviceDriver::new_single(
            spi,
            clock,
            mosi,
            None::<AnyInputPin>,
            Some(cs),
            &SpiDriverConfig::new().dma(Dma::Auto(BYTES)),
            &SpiConfig::new().baudrate(40.MHz().into()),
        )?;
        let mut reset = PinDriver::output(rst)?;
        reset.set_low()?;
        FreeRtos::delay_ms(20);
        reset.set_high()?;
        FreeRtos::delay_ms(120);
        let mut s = Self {
            spi,
            dc: PinDriver::output(dc)?,
            _reset: reset,
            strip: vec![0; BYTES],
        };
        s.command(0x11, &[])?;
        FreeRtos::delay_ms(120);
        // Waveshare ST7789V2 IPS settings. MADCTL swaps axes for the USB-down case.
        let rotation = if super::FLIP { 0xa0 } else { 0x60 };
        let init: &[(u8, &[u8])] = &[
            (0x3a, &[0x55]),
            (0x36, &[rotation]),
            (0xb0, &[0, 0xf0]),
            (0xb2, &[12, 12, 0, 0x33, 0x33]),
            (0xb7, &[0x35]),
            (0xbb, &[0x19]),
            (0xc0, &[0x2c]),
            (0xc2, &[1]),
            (0xc3, &[0x12]),
            (0xc4, &[0x20]),
            (0xc6, &[0xf]),
            (0xd0, &[0xa4, 0xa1]),
            (
                0xe0,
                &[
                    0xf0, 9, 0x13, 0x12, 0x12, 0x2b, 0x3c, 0x44, 0x4b, 0x1b, 0x18, 0x17, 0x1d, 0x21,
                ],
            ),
            (
                0xe1,
                &[
                    0xf0, 9, 0x13, 0x0c, 0x0d, 0x27, 0x3b, 0x44, 0x4d, 0xb, 0x17, 0x17, 0x1d, 0x21,
                ],
            ),
            (0x21, &[]),
            (0x13, &[]),
            (0x29, &[]),
        ];
        for &(op, data) in init {
            s.command(op, data)?;
        }
        FreeRtos::delay_ms(30);
        Ok(s)
    }

    fn command(&mut self, op: u8, payload: &[u8]) -> Result<(), EspError> {
        self.dc.set_low()?;
        self.spi.write(&[op])?;
        self.dc.set_high()?;
        if !payload.is_empty() {
            self.spi.write(payload)?;
        }
        Ok(())
    }

    pub fn draw(&mut self, pose: Pose) -> Result<(), EspError> {
        self.command(0x2a, &[0, 20, 1, 43])?;
        self.command(0x2b, &[0, 0, 0, 239])?;
        self.command(0x2c, &[])?;
        for y in (0..HEIGHT).step_by(ROWS) {
            pose.render(y, &mut self.strip);
            self.spi.write(&self.strip)?;
        }
        Ok(())
    }
}
