# DeskCat: an ESP32-S3 desk cat that reacts to touch, music, and coding agents

English | [한국어](README.ko.md)

![DeskCat, a 3D-printed cat with an ESP32-S3 touch screen for a face](docs/banner.png)

DeskCat turns a [Waveshare ESP32-S3-Touch-LCD-1.69](https://docs.waveshare.com/ESP32-S3-Touch-LCD-1.69) into a desk cat with animated eyes. On USB power alone, it blinks, looks around, and reacts to touch. Pair it with an Apple Silicon Mac over Bluetooth, and it also reacts to music and to Claude Code, OpenCode, and Codex sessions.

Try colors and expressions on the [DeskCat website](https://rapidrabbit76.github.io/deskcat/), then download a 3MF project in your colors.

## What's in this repository

| Path | Contents |
|---|---|
| `firmware/` | Rust firmware for the ESP32-S3 (ESP-IDF 5.4.4, NimBLE) |
| `shared/` | Face renderer and command parser. The firmware, the app preview, and the GIFs in this README use the same code |
| `app/manager/` | DeskCat menu bar app for Apple Silicon Macs (Rust, GPUI) |
| `app/mac/` | `deskcat` command-line client for Bluetooth and USB |
| `app/hooks/` | Claude Code, OpenCode, and Codex hooks |
| `hardware/` | 3D-printable case and docks, with a Bambu Studio project |
| `site/` | Source of the DeskCat website |

## What you need

- A Waveshare ESP32-S3-Touch-LCD-1.69 (the touch model) and a USB-C data cable. A battery is optional.
- An Apple Silicon Mac for the app and the command-line client. After you flash the firmware, the cat runs without a Mac.
- A 3D printer, if you want the case.

## Install

Download the files from the [latest release](https://github.com/rapidrabbit76/deskcat/releases/latest).

| File | Contents |
|---|---|
| `DeskCat-<version>-arm64.dmg` | The Mac app |
| `DeskCat-<version>-macOS-arm64.zip` | The Mac app, the `deskcat` CLI, the agent hooks, and `deskcat-app.bin` |
| `deskcat-app.bin` | Firmware app image for offset `0x50000` |
| `deskcat-s3.bin` | Full firmware image with bootloader and partition table, for offset `0x0` |
| `DeskCat.3mf` | Bambu Studio project for the case and docks |

### Flash the firmware

Install [espflash](https://github.com/esp-rs/espflash) 4.x with `cargo install espflash`. Connect the board over USB and find its port:

```sh
espflash list-ports
```

The commands below use `/dev/cu.usbmodem1101`. Replace it with your port. Before you write anything, back up the whole 16 MB flash:

```sh
espflash read-flash -p /dev/cu.usbmodem1101 0x0 0x1000000 backup.bin
```

The firmware was tested on a board that kept its factory bootloader and partition table and received only the app image. To check that your board has the same layout, read and print its partition table:

```sh
espflash read-flash -p /dev/cu.usbmodem1101 0x8000 0xc00 partitions.bin
espflash partition-table partitions.bin
```

If the `factory` partition starts at `0x50000` and its size is `0x280000`, write the app image:

```sh
espflash write-bin -p /dev/cu.usbmodem1101 0x50000 deskcat-app.bin
```

If your layout is different, `deskcat-s3.bin` replaces the bootloader and the partition table with the ESP-IDF defaults. Write it only at `0x0`, never at `0x50000`. This path has not been tested on hardware.

```sh
espflash write-bin -p /dev/cu.usbmodem1101 0x0 deskcat-s3.bin
```

After a reset, the cat wakes up with its saved eye shape.

### Install the Mac app

1. Open the DMG and drag **DeskCat** to **Applications**.
2. Open DeskCat. The release has an ad hoc signature and is not notarized, so macOS blocks the first launch. Open **System Settings > Privacy & Security** and click **Open Anyway**.
3. Choose a language. The app supports English, Korean, Japanese, Simplified Chinese, and Traditional Chinese.
4. Click **Allow Bluetooth and scan**. Allow Bluetooth access when macOS asks.

If you denied Bluetooth access, open **Permissions**, click **Open System Settings**, allow DeskCat, and click **Check again**. If Bluetooth is off, turn it on first. To look around the app without a cat, click **Connect later**.

### Pair your cat

1. Connect the cat to USB power and open DeskCat. The app scans for nearby cats for 4 seconds.
2. In **Nearby devices**, click **Pair** next to your cat. Each cat advertises as `Cat-` and four hex digits from its Bluetooth address, for example `Cat-0916`. If macOS shows a pairing request, approve it.
3. The app reads the encrypted settings and saves the cat in **My devices**.
4. To add another cat, click **Scan again**. When you select a cat in **My devices**, the app closes the current connection. The app controls one cat at a time.

While it waits for Bluetooth authentication, the cat looks left and right. When pairing or reconnecting succeeds, lightning bolts appear on both sides and the eyes shiver for 0.56 seconds.

## Use it without a Mac

![Eyes rendered by the shared Rust renderer](docs/eyes.gif)

The cat blinks and looks around on its own. The controls below assume the case stands upright with the USB-C port at the bottom.

| Input | Reaction |
|---|---|
| Touch and drag | The eyes follow your finger |
| Short tap | Blushes and smiles |
| Touch for about 1 second, then release | Looks surprised |
| Shake two or three times | Both eyes spin for 2 seconds. Ignored while asleep |
| Left button (PWR) | Power circuit only. The firmware assigns no action |
| Middle button (BOOT), short press | Winks on release |
| Middle button (BOOT), 1 second | Next eye shape: oval, round, square, cat, pixel, heart, star, diamond, moon, wide |
| Right button (RST) | Reboots |

![The ten eye shapes](docs/styles.png)

The cat never sleeps on its own. After a `sleep` command, touch and buttons don't wake it. Send `wake`, or reset or power cycle the board. To enter download mode, hold BOOT while you reset.

When nobody touches the cat for a while, it looks up twice and asks to play. If you touch the screen, it smiles. Otherwise it goes back to its expression after 6 seconds.

![DeskCat asking to play](docs/beg.gif)

## Use the Mac app

DeskCat runs as a manager window and a cat icon in the menu bar. Closing the window or pressing ⌘W hides the window and keeps the Bluetooth connection. To bring the window back, choose **Open DeskCat Manager** from the menu bar icon. To quit, choose **Quit DeskCat** or press ⌘Q in the window.

![Connection, music, and agent reactions, rendered by the shared renderer](docs/reactions.gif)

### Customize the eyes

![Customize eyes](site/assets/en-eyes-settings.webp)

In **Customize eyes**, choose one of ten eye shapes and set **Eye size** from 60% to 140%. Drag the R, G, and B sliders (0 to 255) to mix the eye color. The app preview and the cat change while you drag, and the cat saves the color when you release the slider. **Reset color** restores `#38E4FF`. Black eyes are invisible on the black screen.

- To type a value, click the number to the right of a slider, enter 0 to 255, and press Enter. Esc cancels.
- With a slider focused, an arrow key changes it by 1. Shift with an arrow key changes it by 10.
- In **Palette**, move the hue bar and the color field or pick a suggested color, then click **Apply**.
- **Brightness** and **Horizontal offset** also have sliders.
- Eye presets are saved per cat.

The cat stores its eye shape, size, color, and idle time, so they survive a reboot.

**Idle time** sets how long the cat waits before it asks to play: 1 to 120 minutes per cat, or 0 to turn it off. The default is 10 minutes. The timer starts after the last touch, button press, or command, and adds a random 0 to 50%. With 10 minutes, the cat asks after 10 to 15 minutes. Reading the status does not reset the timer. **Preview** plays the reaction on the cat now. The cat doesn't ask while asleep, and it keeps asking when the Mac is disconnected.

### Play a motion

![Motions](site/assets/en-motions.webp)

**Motions** has 12 motions: Bounce, Dance, Nod, Shake head, Peek, Head tilt, Shy, Love, Sparkle, Doze off, Sad, and Giggle. Each motion returns to the default expression after about 2.6 seconds.

### React to music

Music reactions need macOS 14.2 or later. Open **Music**, turn on **Music reactions**, and allow DeskCat in **System Settings > Privacy & Security > Screen & System Audio Recording**. In **Reaction mode**, choose **Equalizer** or **Move to the beat**. Then set **Sensitivity** and **Intensity**.

- DeskCat reacts to all sound the Mac plays, including notifications and calls. It doesn't store audio.
- The Mac measures 7 frequency bands and sends them about every 80 ms. Each eye shows bars in the eye color.
- After 0.5 seconds of silence, the cat goes back to its expression.
- **Sensitivity** sets how much the sound is amplified. **Intensity** sets the height of the bars.
- Turning the reaction off or disconnecting stops the capture.
- On firmware 0.7.1, the cat shows the older rhythm motion instead of the equalizer.

Music and lock reactions are off by default. **Sleep when Mac locks** turns the screen off while the Mac is locked. Unlocking doesn't wake a cat that you put to sleep yourself. Music, lock, and agent reactions work on USB power without a battery.

The app also shows the battery voltage, which the cat reads from GPIO1 about every 15 seconds, and an estimated charge for a 1-cell lithium battery. On USB power, the app can't tell whether a battery is connected or charging.

### Change the app settings

![General settings](site/assets/en-general.webp)

**General** sets the theme, the language, **Open at login** (macOS 13 or later), **Keep in menu bar**, **Hide window at launch**, **Auto-connect to last device**, and **Reconnect if disconnected**. A manual disconnect cancels automatic reconnection. Press ⌘, to open **General**, and Esc to go back.

The app saves its settings in `~/Library/Application Support/DeskCat/settings.json` and reads older `integrations.txt` files. **Reset settings** keeps your cats and the installed hooks.

The 8 characters under a cat's name are the start of the device ID that macOS assigned. **Remove from list** deletes the cat from `~/Library/Application Support/DeskCat/devices.tsv`. To delete the system pairing too, remove the cat in the macOS Bluetooth settings.

### Troubleshooting

- If a cat doesn't appear, close other Bluetooth connections to it, such as `deskcat watch`, and scan again.
- If the app reports that the settings characteristic is missing, update the firmware.
- **Sleep** turns the screen off, and the screen stays off after you disconnect. Reconnect and click **Wake**, or send `wake` over USB.
- If you rebuild the app with an ad hoc signature, macOS can ask for permissions again. To sign with a certificate, set `DESKCAT_SIGN_IDENTITY` when you run `app/manager/package.sh`.

## React to Claude Code, OpenCode, and Codex

![Agents](site/assets/en-agents-dark.webp)

Open **Agents** to see whether each CLI is installed and whether its DeskCat integration is installed. Choose an agent icon at the top to set the reaction for each event. After **Install** or **Repair**, start a new session in that agent. In Codex, review and trust the DeskCat commands in `/hooks`.

| Event | Claude Code | OpenCode 2 | Codex | Expression |
|---|---|---|---|---|
| Task starts | `UserPromptSubmit` | `session.execution.started` | `UserPromptSubmit` | Looks up |
| Tool succeeds | `PostToolUse` | `session.tool.success` | `PostToolUse` | Winks, at most once every 12 seconds |
| Tool fails | `PostToolUseFailure` | `session.tool.failed` | Not supported | Dizzy |
| Waiting for approval | `PermissionRequest` | `permission.asked`, `form.created` | `PermissionRequest` | Asks to play |
| Response done | `Stop` | `session.execution.succeeded` | `Stop` | Smiles |
| Run fails | `StopFailure` | `session.execution.failed` | Not supported | Dizzy |

"Response done" means the agent finished its reply. DeskCat doesn't read test results or answers. The hooks send only the event name to `~/Library/Application Support/DeskCat/hooks/events.sock`. The app limits overlapping events, so the expression doesn't change too often.

- **Test expression** sends the reaction straight to the connected cat. To confirm that the hooks run, check the last received time. The time counts from app launch.
- Agent colors only mark agents in the app. The cat keeps its eye color.
- While sound plays, the equalizer takes priority over agent expressions. To show agent expressions first, turn off **Prioritize music** in **Music**. When the sound stops, ongoing work or a reaction that is still valid shows again.
- If events stop arriving, the working expression ends after at most 5 minutes.
- Sleep and direct touch take priority over music.
- Turning a reaction off keeps the hooks. **Remove** deletes only that agent's DeskCat integration.

The app runs its bundled installer with `/usr/bin/python3`. If macOS asks to install the command line developer tools, install them first.

To install from a terminal, run `python3 app/hooks/install.py --agent codex` in the repository, or `python3 hooks/install.py --agent codex` in the unzipped `DeskCat` folder. `--agent` takes `claude`, `opencode`, or `codex`. Without `--agent`, the script installs the Claude Code and OpenCode hooks. `--status` shows the installation, and `--remove` removes it. Before it changes anything, the script backs up the Claude Code settings and Codex's `$CODEX_HOME/hooks.json` (default `~/.codex/hooks.json`) to `~/Library/Application Support/DeskCat/backups/`.

Claude Code and Codex share `~/.local/bin/deskcat-event`. Other `CODEX_HOME` directories can use it too, so removing an integration leaves the file in place. With a cat connected, run `~/.local/bin/deskcat-event done` and the cat smiles.

## Control the cat from a terminal

The `deskcat` CLI is in the `dist/` folder of the release zip and of a source build. Run it from the unzipped `DeskCat` folder or from the repository root:

```sh
./dist/deskcat status
./dist/deskcat happy
./dist/deskcat eyes cat
./dist/deskcat rgb 237 81 146
./dist/deskcat look -70 15
./dist/deskcat watch
```

By default, the CLI connects over Bluetooth to the first DeskCat it finds. To choose between several cats, use the app. The first time, allow Bluetooth for your terminal app in **System Settings > Privacy & Security > Bluetooth**. `watch` prints status changes until you press Ctrl+C. A cat accepts one Bluetooth connection at a time, so stop `watch` before you send other Bluetooth commands, or use USB from a second terminal.

```sh
./dist/deskcat --usb status
./dist/deskcat --usb surprise
```

`--usb` finds the Espressif `303A:1001` port. If several boards are connected, set the port, for example `DESKCAT_PORT=/dev/cu.usbmodem1101 ./dist/deskcat --usb status`. Close any serial monitor that holds the port.

| Command | Range or meaning |
|---|---|
| `eyes NAME` | `oval`, `round`, `square`, `cat`, `pixel`, `heart`, `star`, `diamond`, `moon`, or `wide` |
| `size N`, `scale N` | Eye size, 60 to 140%. `size` saves the value, and `scale` only previews it |
| `attention N`, `beg` | Idle time, 1 to 120 minutes, or 0 to turn it off. `beg` asks to play now |
| `rgb R G B`, `tint R G B` | Each channel 0 to 255. `rgb` saves the color, and `tint` only previews it |
| `happy`, `wink`, `surprise`, `dizzy` | Short expressions that end on their own. `dizzy` plays the shake reaction |
| `idle` | Ends the current expression and returns to the default behavior |
| `sleep`, `wake` | Turns the screen and backlight off or on. Bluetooth and USB keep working while asleep |
| `look X Y` | -100 to 100 on each axis. Right and down are positive |
| `light N` | Backlight PWM, 1 to 100%. 35% after a reboot |
| `offset N` | Horizontal center, -20 to 20 pixels. Positive moves right. +11 after a reboot |
| `status`, `watch` | Reads the current expression once, or subscribes to changes |

The Waveshare 3D drawing puts the center of the display area about 1.273 mm left of the glass center. Because 1.273 × 280 / 32.634 ≈ 11, the default offset of +11 centers the eyes at x = 151 for a front view. To check your assembly, compare `offset 8` and `offset 14`.

## Build from source

The release was built on an Apple Silicon Mac with Rust stable, the `esp` toolchain from [espup](https://github.com/esp-rs/espup), `ldproxy`, espflash 4.7, and ESP-IDF 5.4.4. The app uses GPUI 0.3.0 and needs Rust nightly and Xcode.

```sh
cargo test --locked --manifest-path shared/Cargo.toml
cargo test --locked --manifest-path app/mac/Cargo.toml
cargo +nightly test --release --locked --manifest-path app/manager/Cargo.toml
python3 app/hooks/test_hooks.py
bash build.sh
bash app/manager/package.sh
```

- `build.sh` sources `~/export-esp.sh` if it exists, then builds the CLI and the firmware into `dist/`.
- `app/manager/package.sh` builds the app with an ad hoc signature and writes `dist/DeskCat-macOS-arm64.zip` and the DMG. Run `build.sh` first, because the zip includes the CLI and the firmware.
- `cargo run --locked --release --manifest-path shared/Cargo.toml --example preview` renders `docs/eyes.gif` with the firmware renderer. Add `-- --reactions` to render `docs/reactions.gif`.
- If the screen is upside down, `bash build.sh --features flip` builds an image that rotates the screen and the touch coordinates by 180°. Flash the new image to apply it.

To run the hardware test, disconnect the app and run the command below with your cat's name. The test moves the eye shape one step, restores it, and reconnects.

```sh
DESKCAT_BLE_NAME=Cat-0916 cargo +nightly test --release --locked --manifest-path app/manager/Cargo.toml live_control -- --ignored --nocapture
```

## Print the case

Open `hardware/print/DeskCat.3mf` as a project in Bambu Studio and slice it before you print. [hardware/README.md](hardware/README.md) covers the plates, the magnets, the assembly order, the optional battery back, and how to regenerate the files. [hardware/DOCK.md](hardware/DOCK.md) covers the low docks for right-angle USB-C cables.

## Bluetooth and USB protocol

`Request` in `shared/src/lib.rs` parses the commands. `shared/src/render.rs` renders RGB565 frames, and `firmware/src` handles the display, touch, USB, and Bluetooth.

NimBLE uses Just Works pairing with bonding. Subscribing to status notifications starts encryption, and reads and control writes require it. There is no PIN or owner check. Each write carries one command of at most 20 ASCII bytes. A successful write means that the cat queued the command.

| GATT | UUID |
|---|---|
| Service | `13e8c610-35dd-45c2-981f-52be8f844c70` |
| Control, write with response | `13e8c611-35dd-45c2-981f-52be8f844c70` |
| Status, read and notify | `13e8c612-35dd-45c2-981f-52be8f844c70` |
| Settings, read and notify | `13e8c613-35dd-45c2-981f-52be8f844c70` |

The settings value is 10 bytes, in this order: version `3`, eye shape `0..9`, brightness `1..100`, horizontal offset as `i8`, asleep `0` or `1`, R, G, B, eye size, and idle time. Since 0.5.0, the app also reads the older 5-byte and 8-byte values and shows only the features they support. Older apps can't read the new value, so update the app together with the firmware. The LCD shows RGB565 color, so nearby colors can look the same.

Over USB Serial/JTAG, send the same commands followed by LF. To discard a partial line from an earlier connection, start with `0x02`. The cat replies `OK <expression>` or `ERR command`. Status events print as `DeskCat: <expression>` and can mix with boot logs. `watch` is a feature of the Mac client.

The firmware follows the [Waveshare board documentation](https://docs.waveshare.com/ESP32-S3-Touch-LCD-1.69) and the [official examples](https://github.com/waveshareteam/ESP32-S3-Touch-LCD-1.69/tree/f24f10d53d4cff5c2e2ac47a2e23da39a82454a6/examples/arduino/examples).

## License

The software is licensed under the [MIT License](LICENSE). The case and dock files in `hardware/` and the 3MF kit in `site/assets/kit.zip` are licensed under [CC BY-NC-SA 4.0](hardware/LICENSE). `site/fflate.js` is [fflate](https://github.com/101arrowz/fflate) under its own MIT license.
