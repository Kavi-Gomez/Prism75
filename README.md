![Prism75 showing an Aurora wave across the 80 keys of an AULA F75](docs/aurora.svg)

# Prism75

Prism75 is a Rust tray app that matches the **wired AULA F75** to the colors on your primary Windows display. It samples the screen once a second and animates 80 keys between samples. A page of purple artwork can wash the keyboard in violet while its turquoise details move across the keys as a wave.

[Build the app](#build-from-rust-source) · [How it works](docs/design.md) · [What changed](CHANGELOG.md)

**Compatibility** — 64-bit Windows, USB cable, ANSI F75. The app was tested on model `0x00CD`. Bluetooth and the 2.4 GHz receiver use different interfaces and are unsupported.

> **Does your I key work normally?** Set **I key compensation → Off** in the tray. The default is designed for the original keyboard, which lost its blue LED on that key.

## Use it

1. Select wired mode on the keyboard and connect it by USB.
2. [Build the app](#build-from-rust-source) and place **Prism75.exe** in a writable folder. Double-click it to start syncing.
3. Click the icon with three colored waves in the Windows notification area. It may be under the up arrow. Opening the app again also opens this menu at the pointer.
4. Pick a pattern, brightness or motion speed. Hover over the icon to see the current dominant color. **Connection details** shows the number of accepted frames.

**Pause screen sync** stops capture and USB lighting updates. **Exit Prism75** also closes the app. The board should resume its stored effect after a short delay. An optional command-line switch, `Prism75.exe --exit`, closes an existing instance.

### Start at sign-in

Press **Win + R**, enter `shell:startup`, and place a shortcut to the executable in that folder. Remove the shortcut to disable startup. The app makes no automatic startup changes.

Preferences are saved in `Prism75.ini` beside the executable when you change a setting. If you move the app, take that file along and update any shortcut.

## Patterns

| Name | Lighting |
| --- | --- |
| Aurora | A smooth wave of the dominant color with a bright, curved crest in a secondary color. Default at 75% brightness and normal speed. |
| Ripple | Rings spread out from the middle of the keyboard. |
| Twin comets | Two points of light move in opposite directions with fading trails. |
| Solid | Keys follow the dominant color, subject to the I key setting. Choose 100% brightness for the closest RGB match. A black screen turns the lights off. |

The animated modes lift very dark colors for legibility. On mostly gray pages, the crest uses a blue or violet highlight if no strong secondary color is present.

## I key compensation

Open **I key compensation** in the tray menu. The setting applies to every pattern, including Solid. The tray shows the sampled screen color before adjustments.

- **Turn off I when blue is needed** is the default. If the final color for I uses any blue, including white or gray, its light turns off. It comes back automatically for red, green, yellow and other mixtures of red and green. All other keys keep their original colors.
- **Blend nearby keys** softens the yellow cast of white on I, gives pure blue a dim green center, and gradually restores blue across nearby keys. Keys farther than 2.4 key widths from I retain their original colors.
- **Red and green only (whole board)** keeps Solid uniform by avoiding blue everywhere. Pure blue becomes amber.
- **Off** restores the original RGB commands. Select it if you repair the blue LED.

## Performance and privacy

Once per second a separate thread samples the primary screen at 128 × 72. The most common group of similar RGB values wins, including black, gray and white. The mean RGB value within that group drives the base color. A 680 ms fade smooths changes. The program keeps the palette in memory and does not write screenshots, log screen colors, read keystrokes or use the network.

A separate thread streams temporary RGB frames over USB, capped around 19 frames per second and reduced to around 10 when Solid is stable. The program checks the HID descriptor and F75 model before sending lighting. It never writes the keyboard's permanent settings, keymaps or firmware.

## If the wave stops

- This build supports wired USB only. Check the mode switch and cable. The app retries automatically.
- Close other RGB software that might send lighting to the same keyboard. If typing feels different, pause Prism75.
- Protected video and some exclusive fullscreen games can appear black to Windows desktop capture. Try a borderless window.
- If the tray icon is hidden, open the executable again.

## Build from Rust source

Use stable Rust for `x86_64-pc-windows-msvc` with Visual Studio C++ Build Tools and the Windows SDK. In Developer PowerShell, put `rc.exe` on PATH for the custom icon. If you already have a checkout, skip the first two commands.

```powershell
git clone https://github.com/Kavi-Gomez/Prism75.git
Set-Location Prism75
cargo test --locked --all-targets
cargo build --locked --release
Start-Process .\target\release\prism75.exe
```

The release build produces `target\release\prism75.exe`. Unit tests use synthetic data and require no keyboard. Run `cargo run --locked --example preview` to regenerate the diagram above with compensation disabled.

Exit the tray app before running the optional hardware check. Run `cargo run --locked --release --example check` for identification and one color sample. Add `-- --live` for a six-second lighting test. The diagnostic prints the sampled color to your terminal.

## Protocol references

The USB implementation uses the [wired identity, LED map and volatile streaming documentation](https://github.com/releasium/f75-studio/blob/main/docs/protocol/aula-f75.md) and conservative pacing based on [Keylux's hardware observations](https://github.com/SibteProf/keylux/blob/main/docs/PROTOCOL.md). This is an independent app.
