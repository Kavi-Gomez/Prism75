# How Prism75 works

[Back to the project](../README.md)

The starting point was a simple request. Find the most common color on screen every second and make a wired F75 respond. Two details shaped the implementation. The keyboard needs a continuing stream of frames for live effects, and the original board has a broken blue LED under **I**.

## One screen sample, many lighting frames

```mermaid
flowchart LR
    A[Primary display] -->|Once per second| B[128 × 72 pixels]
    B --> C[Dominant color and accent]
    C --> D[680 ms transition]
    D --> E[Per-key pattern]
    F[Tray settings] --> E
    E --> G[Brightness and LED compensation]
    G --> H[Temporary USB frame]
```

### Finding the color people see

Imagine a dark gray window with a small red button. Averaging every pixel would tint the entire background red. Instead, [screen.rs](../src/screen.rs) groups the 9,216 sampled pixels into 4,096 buckets using the upper four bits of each channel. The largest bucket wins. Its full-resolution RGB sums give the mean of that group. A gray background stays gray.

For the accent, tiny groups and colors too close to the base drop out. The score rewards frequency, channel spread and distance from the base. That red button can now influence the wave crest. If the screen has no good accent, the app derives one. Solid mode uses only the base color.

The primary display is sampled through Windows GDI. The sampler releases the bitmap and device contexts after each capture. Only the palette crosses into the lighting thread. Protected surfaces, HDR conversion and exclusive fullscreen rendering can affect the colors GDI returns.

### Keeping the wave moving

[engine.rs](../src/engine.rs) separates capture from USB output. It takes a short lock to exchange the palette and preferences. Neither screen capture nor USB transfer holds that lock. The renderer blends toward the new palette over 680 milliseconds using a smoothstep curve. It uses elapsed time for motion so timing jitter has less effect on animation speed.

The target interval is 52 ms for motion and 100 ms for stable Solid output. Windows scheduling and USB transfer time can lower the actual frame rate. Pausing releases the device and suspends sampling. A reconnect goes through model identification again.

### Placing the LEDs

The keyboard has 80 illuminated keys in a 126-slot frame. Electrical slot numbers and physical positions differ. [pattern.rs](../src/pattern.rs) stores the LED number and the center of each key, including wider keys and gaps. This lets a ripple cross a staggered layout without bending around the spacebar. Unused slots stay black.

Aurora combines two moving curves, Ripple uses distance from the center, and Twin comets draws two fading trails. The [preview generator](../examples/preview.rs) calls the same renderer with a fixed palette and time. Its SVG illustrates requested RGB values. Real keycaps and LED brightness affect the result.

## Identifying the keyboard before sending color

Several devices share USB ID `258A:010C`. [keyboard.rs](../src/keyboard.rs) checks the HID collection, feature-report length and model response. The wired identity request must return the expected header and a recognized model. The code accepts `0x00CD`, `0x00E1` and `0x0191`. Only the first model was physically tested for this project.

The live report is 520 bytes. The first eight bytes describe the command and payload length, followed by 126 interleaved RGB triples and zero padding. The app sends the temporary lighting command `0x08` and leaves stored profiles, key bindings and firmware alone. The [F75 protocol notes](https://github.com/releasium/f75-studio/blob/main/docs/protocol/aula-f75.md) informed the layout and identity checks. [Keylux's measurements](https://github.com/SibteProf/keylux/blob/main/docs/PROTOCOL.md) informed the conservative update rate.

## The missing blue channel

The original I key can still display red and green. Asking it for white produces yellow, since only two channels light up. The first workaround softened the mismatch by blending nearby keys. The preferred solution became more specific. Leave every other key alone and turn off I only when it needs blue.

The renderer checks the final output byte for blue at slot 50 **after brightness and rounding**. This prevents a tiny fractional value from triggering a blackout. A later frame with zero blue restores the requested red and green automatically.

| Requested RGB for I | Default output | Reason |
| --- | --- | --- |
| `255, 180, 0` | `255, 180, 0` | The two working channels can reproduce amber. |
| `0, 0, 255` | `0, 0, 0` | Blue is unavailable. |
| `255, 255, 255` | `0, 0, 0` | Avoid a yellow key in a field of white. |
| `25, 25, 25` | `0, 0, 0` | Even neutral gray uses blue. |

The workaround applies to lighting only. A healthy board should use **I key compensation → Off**.

## Verification

- The initial six-second live test delivered 95 accepted frames. A person at the keyboard confirmed the moving wave was visible. USB success alone cannot verify the emitted color.
- On that Windows PC, one early Aurora run used about 22 MiB of working memory and 0.78% of one CPU core over 74 seconds. Those values describe one machine and build. They exclude work performed in other processes or on the GPU.
- Tests cover valid and invalid identities, packet layout, channel ordering, histogram selection, 80 unique LEDs, motion, brightness limits and the blue-channel workaround. Run `cargo test --locked --all-targets` on Windows.
- For a visual check, choose Solid at full brightness and display red, green, blue and white in turn. With the default workaround, I should light on red and green, go dark on blue and white, and recover when red returns.
