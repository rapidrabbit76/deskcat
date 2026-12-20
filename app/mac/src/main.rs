use anyhow::{Context, Result, bail};
use btleplug::api::{Central, Manager as _, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::{Manager, Peripheral};
use deskcat::{characteristic, subscribe_status};
use deskcat_core::{CONTROL, Request, SERVICE, STATUS};
use futures_util::StreamExt;
use std::time::Duration;
use tokio::time::{sleep, timeout};
use uuid::Uuid;

const USAGE: &str = "deskcat [--dry-run] [--usb] happy|surprise|dizzy|beg|sleep|wake|wink|idle|eyes oval|round|square|cat|pixel|heart|star|diamond|moon|wide|size 60..140|attention 0..120|rgb R G B|tint R G B|look X Y|light 1..100|offset -20..20|status|watch\nX,Y: -100..100; R,G,B: 0..255";

fn usb(cmd: &str) -> Result<()> {
    use std::io::{BufRead, BufReader, Write};
    let path = if let Ok(path) = std::env::var("DESKCAT_PORT") {
        path
    } else {
        let ports:Vec<_>=serialport::available_ports()?.into_iter().filter(|p| {
            p.port_name.starts_with("/dev/cu.") && matches!(&p.port_type,serialport::SerialPortType::UsbPort(u) if u.vid==0x303a && u.pid==0x1001)
        }).collect();
        if ports.len() != 1 {
            bail!("Set DESKCAT_PORT=/dev/cu.usbmodem… to select the board");
        }
        ports[0].port_name.clone()
    };
    let mut port = serialport::new(path, 115200)
        .timeout(Duration::from_millis(500))
        .open()?;
    let watch = cmd == "watch";
    let request = if watch { "status" } else { cmd };
    port.write_all(format!("\x02{request}\n").as_bytes())?;
    let mut input = BufReader::new(port);
    let mut line = String::new();
    let start = std::time::Instant::now();
    let mut ready = false;
    loop {
        if !ready && start.elapsed() > Duration::from_secs(3) {
            bail!("No USB reply from DeskCat");
        }
        match input.read_line(&mut line) {
            Ok(0) => bail!("DeskCat disconnected"),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => continue,
            Err(e) => return Err(e.into()),
        }
        let text = line.trim();
        if text.starts_with("ERR ") {
            bail!("{text}");
        }
        if let Some(state) = text.strip_prefix("OK ") {
            println!("{state}");
            ready = true;
            if !watch {
                return Ok(());
            }
        } else if watch && let Some(state) = text.strip_prefix("DeskCat: ") {
            println!("{state}");
        }
        line.clear();
    }
}

async fn connect() -> Result<Peripheral> {
    let manager = Manager::new().await?;
    let adapter = manager
        .adapters()
        .await?
        .into_iter()
        .next()
        .context("Bluetooth adapter unavailable")?;
    let service = Uuid::parse_str(SERVICE)?;
    adapter
        .start_scan(ScanFilter {
            services: vec![service],
        })
        .await?;
    let found = timeout(Duration::from_secs(8), async {
        loop {
            for p in adapter.peripherals().await? {
                if p.properties()
                    .await?
                    .is_some_and(|info| info.services.contains(&service))
                {
                    return Ok::<_, anyhow::Error>(p);
                }
            }
            sleep(Duration::from_millis(150)).await;
        }
    })
    .await;
    adapter.stop_scan().await?;
    let p = found.context(
        "DeskCat not found. Check power, Bluetooth permission and other connected clients.",
    )??;
    p.connect().await?;
    p.discover_services().await?;
    Ok(p)
}

async fn run(p: &Peripheral, cmd: &str) -> Result<()> {
    let mut stream = p.notifications().await?;
    let state = timeout(Duration::from_secs(40), subscribe_status(p))
        .await
        .context("Bluetooth pairing timed out")??;
    if !matches!(cmd, "status" | "watch") {
        let ch = characteristic(p, CONTROL)?;
        p.write(&ch, cmd.as_bytes(), WriteType::WithResponse)
            .await?;
        println!("{cmd}");
    } else if cmd == "status" {
        println!("{state}");
    } else {
        let id = Uuid::parse_str(STATUS)?;
        println!("{state}");
        loop {
            tokio::select! {
                _=tokio::signal::ctrl_c()=>break,
                value=stream.next()=>{
                    let v=value.context("DeskCat disconnected")?;
                    if v.uuid==id {println!("{}",std::str::from_utf8(&v.value)?);}
                }
            }
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1).peekable();
    let dry = args.next_if(|s| s == "--dry-run").is_some();
    let wired = args.next_if(|s| s == "--usb").is_some();
    let cmd = args.collect::<Vec<_>>().join(" ");
    if matches!(cmd.as_str(), "" | "--help" | "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    if Request::parse(cmd.as_bytes()).is_none()
        && (dry || !matches!(cmd.as_str(), "status" | "watch"))
    {
        bail!(USAGE);
    }
    if dry {
        println!("{cmd}");
        return Ok(());
    }
    if wired {
        return usb(&cmd);
    }
    let p = timeout(Duration::from_secs(35), connect())
        .await
        .context("Bluetooth timed out. Allow Bluetooth for the terminal in System Settings > Privacy & Security, or use --usb.")??;
    let result = if cmd == "watch" {
        run(&p, &cmd).await
    } else {
        timeout(Duration::from_secs(45), run(&p, &cmd))
            .await
            .context("GATT operation timed out")
            .and_then(|r| r)
    };
    let _ = timeout(Duration::from_secs(2), p.disconnect()).await;
    result
}
