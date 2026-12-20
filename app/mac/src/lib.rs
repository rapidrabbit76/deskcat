use anyhow::{Context, Result};
use btleplug::{
    api::{Characteristic, Peripheral as _},
    platform::Peripheral,
};
use deskcat_core::{SERVICE, STATUS};
use tokio::time::{Duration, sleep};
use uuid::Uuid;

pub fn characteristic(p: &Peripheral, uuid: &str) -> Result<Characteristic> {
    let id = Uuid::parse_str(uuid)?;
    let service = Uuid::parse_str(SERVICE)?;
    p.characteristics()
        .into_iter()
        .find(|c| c.uuid == id && c.service_uuid == service)
        .context("DeskCat 특성이 없습니다. 펌웨어를 업데이트하세요.")
}

pub async fn subscribe_status(p: &Peripheral) -> Result<String> {
    let status = characteristic(p, STATUS)?;
    // NimBLE initiates link encryption when the client enables protected notifications.
    p.subscribe(&status).await?;
    loop {
        match p.read(&status).await {
            Ok(data) => return Ok(String::from_utf8(data)?),
            Err(e)
                if e.to_string()
                    .to_ascii_lowercase()
                    .contains("encryption is insufficient") =>
            {
                sleep(Duration::from_millis(350)).await
            }
            Err(e) => return Err(e.into()),
        }
    }
}
