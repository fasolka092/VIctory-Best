<div align="center">

# VIctory-Best

**An Xbox Series compatibility layer for Windows, tuned for NVIDIA GeForce RTX**

![Built for NVIDIA RTX](https://img.shields.io/badge/built%20for-GeForce%20RTX-76B900?style=for-the-badge&logo=nvidia&logoColor=white)
![DLSS](https://img.shields.io/badge/DLSS-Super%20Resolution%20%2B%20Frame%20Generation-76B900?style=for-the-badge)
![Direct3D 12](https://img.shields.io/badge/Direct3D-12-1f1f1f?style=for-the-badge)
![Rust](https://img.shields.io/badge/Rust-pinned%20toolchain-1f1f1f?style=for-the-badge&logo=rust&logoColor=white)
![License](https://img.shields.io/badge/license-GPL--3.0--or--later-76B900?style=for-the-badge)

</div>

---

VIctory-Best runs an Xbox Series title natively on Windows from files **you** supply. **Since 2026-12-08 it is
based on [LarpCity `larp`](https://github.com/larpcity/larp)** (GPL-3.0-or-later; itself a modified
[VIctory](https://github.com/Marvisak/VIctory) by way of CNF's `larp`): its `main` at `4cca837`, eight reviewed
fixes past its `v1.2.6-rc.2`, plus the changes below, tested on an RTX 50-series card with the Series X profile.

> **This repository contains no game files, code or assets.** You need your own legally obtained copy of the
> title. This project is not affiliated with or endorsed by the title's developer or publisher, nor by NVIDIA, nor
> by LarpCity. **This is not an official LarpCity build**: official ones come only from
> [larpcity/larp releases](https://github.com/larpcity/larp/releases). A build from here shows `LarpCity dev` in the
> window title and `larp build dev` in its log. Everything else (the `Larp\` folder, `larp.exe`, `settings.ini`, the
> `LARP_*` switches, F9/F10) is LarpCity's, documented in [docs/README-larpcity.md](docs/README-larpcity.md) and
> [docs/](docs/).

**Why the switch.** The same PC, the same title build and save, Series X, 1440p output: LarpCity hooks the title's
own buffer and stream functions instead of watching memory pages and comparing copies, so it holds the console's
30 fps all the time with a third of the memory. The VIctory-NVIDIA-based version (until 2026-12-05) stays on the
[`victory-old`](../../tree/victory-old) branch and in the releases up to `v2026.12.01.3-best`.

| | VIctory-NVIDIA base (2026-12-05) | This version (2026-12-08) |
|---|---|---|
| Frame rate, open world | 18-26 fps | **30 fps** (the console's cap), median frame 33.3 ms |
| Process memory | 27-35 GB | **6-13 GB** |
| Card memory (16 GB card) | full, 14.9 GB | 9-11 GB |
| Shaders made while playing | a few after the preload | almost none (the title is held in its menu and loading screens until its pipelines exist) |

## What this fork adds to LarpCity

| | Change | Why |
|---|---|---|
| 🟩 | **The game's folder is read-only to the title** | the title could write into your copy of the game; its saves, caches and logs go to `data\` and `cache\` as before. The log says `the package folder is read-only to the title` at the start |
| 🟩 | **A pad's presses keep the display awake** | Windows counts keyboard and mouse input as activity, but not a pad's (XInput, SDL, a DualSense over HID): on a pad alone the power plan turned the display off in the middle of play, about every 40 minutes in a 3-hour session (display timeout 15 minutes), while the game kept running; Alt+Tab brought the picture back. A pad pressed now resets the idle timers, at most every 10 s, as input does on the console. A pad left alone still lets the display time out |

## Download and play

Each [release](../../releases) has two zips, laid out exactly as LarpCity's:

| File | Use it when |
|---|---|
| `VIctory-Best-<version>-windows-nvidia-FULL.zip` | a first install: the whole `Larp\` folder (`configure.cmd`, `series-x.cmd`, `series-s.cmd`, `bin\larp.exe`, `bin\shader-replace\`, `bin\dlss\`, `bin\fsr\`, `bin\D3D12\`, the Visual C++ runtime) |
| `VIctory-Best-<version>-windows-nvidia-UPDATE.zip` | updating a LarpCity or VIctory-Best `Larp\` folder: replaces `bin\larp.exe` and `bin\shader-replace\` only; your `data\` (saves) and `cache\` stay |

1. Extract the FULL zip anywhere outside the game's folder.
2. Run `configure.cmd` once and pick the game's folder.
3. Once, from an Administrator PowerShell in `Larp\bin`: `.\larp.exe nv-profile --mb 2048` (the driver's shader heap).
4. Run `series-x.cmd` (or `series-s.cmd` for 6-12 GB cards). The first start makes every shader and pipeline in the
   title's menu and loading screen; it takes a while once. DLSS, its mode, frame generation and the resolution are
   in the F10 menu.

Coming from LarpCity: extract the UPDATE zip over your install (into the folder that *contains* `Larp\`), and keep
your `cache\`. Our two changes do not touch the shader translator, but LarpCity's fixes after `v1.2.6-rc.2` (the
shadow edges and the reflections' squares) do: coming from `v1.2.6-rc.2` or older, the first start translates the
shaders once more.

## Measured

One PC: Windows 11, Ryzen 7 9800X3D, 32 GB RAM, **GeForce RTX 5070 Ti 16 GB** (driver 621.24); Xbox Series build
v1.0.2.1 of the title, Series X profile, output 2560x1440.

| Settings | Result |
|---|---|
| A 6-hour session, DLSS at 0.75 (render 1920x1088), DLSS frame generation 2x, 2026-12-08 | 29.8 fps rendered (30 cap), ~60 shown; the 99th percentile frame 33.8 ms in half of the 5-second windows; card 11.1 GB, process 6-13 GB |
| A 4-hour session, DLSS Performance, ray tracing on, 2026-12-07 | 30.0 fps, 99th percentile 34.9 ms, process ~10.8 GB, card ~9.3 GB |
| Native 1440p (DLSS at 1.0 = DLAA), frame generation 2x, 80 minutes, 2026-12-07 | 28.9 fps rendered: the card is ~97 % busy, so it is the limit here; 99th percentile 35.8 ms; card 12.7 GB |

## Known issues

- **Short stops at scene changes**: about once every 4 minutes a frame of 100-400 ms (rarely up to 1.8 s), at camera
  cuts and when a new area streams in (the draws a frame jump from ~3,000 to ~11,000). Not the layer's heap
  creation (128 MiB heaps are made in 3-7 ms on this PC); not yet explained.
- **One ray-traced structure refused** once in 6 hours: its host size (4.6 MB) is larger than the range the title gave
  it (3.1 MB), so that one object casts no ray-traced shadow or reflection for as long as it is refused.
- Everything listed in LarpCity's own known issues ([docs/troubleshooting-and-crashes.md](docs/troubleshooting-and-crashes.md)).

## Building from source

```
cargo build --release --locked -p larp
```

with the pinned toolchain of `rust-toolchain.toml`. The replacement shaders are compiled by the build into
`target\shader-replace`; see [docs/README-larpcity.md](docs/README-larpcity.md#building-from-source) for the
runtime files a source build's `larp.exe` needs beside it.

## Credits and license

GPL-3.0-or-later, see [LICENSE](LICENSE). All the work below the two changes above is LarpCity's and its
contributors', CNF's `larp`, VIctory's by Marvisak and contributors, and the others credited in
[docs/README-larpcity.md](docs/README-larpcity.md#credits-contributors--license).
