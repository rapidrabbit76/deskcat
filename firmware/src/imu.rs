use esp_idf_svc::hal::{
    delay::{FreeRtos, TickType},
    i2c::I2cDriver,
};
use esp_idf_svc::sys::EspError;

const ADDRESS: u8 = 0x6b;

pub fn start(bus: &mut I2cDriver<'_>) -> anyhow::Result<()> {
    let timeout = TickType::new_millis(15).ticks();
    let mut id = [0];
    bus.write_read(ADDRESS, &[0], &mut id, timeout)?;
    anyhow::ensure!(id == [5], "QMI8658C ID: {id:?}");
    // Standby, auto-increment, ±4 g at 62.5 Hz, accelerometer only.
    for pair in [[0x08, 0], [0x02, 0x40], [0x03, 0x17], [0x08, 1]] {
        bus.write(ADDRESS, &pair, timeout)?;
    }
    // The first sample at 50 ms saturates on this board; allow the filter to settle.
    FreeRtos::delay_ms(150);
    println!("QMI8658C: {:?} (8192/g)", read(bus)?);
    Ok(())
}

pub fn read(bus: &mut I2cDriver<'_>) -> Result<[i16; 3], EspError> {
    let mut data = [0; 6];
    bus.write_read(
        ADDRESS,
        &[0x35],
        &mut data,
        TickType::new_millis(10).ticks(),
    )?;
    Ok(std::array::from_fn(|i| {
        i16::from_le_bytes([data[2 * i], data[2 * i + 1]])
    }))
}
