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
[VIctory](https://github.com/Marvisak/VIctory) by way of CNF's `larp`): its `main` at `fa933920` (2026-12-09),
past its `v1.3.0`, plus the changes below, tested on an RTX 50-series card with the Series X profile.

> **This repository contains no game files, code or assets.** You need your own legally obtained copy of the
> title. This project is not affiliated with or endorsed by the title's developer or publisher, nor by NVIDIA, nor
> by LarpCity. **This is not an official LarpCity build**: official ones come only from
> [larpcity/larp releases](https://github.com/larpcity/larp/releases). The program here is **`best.exe`** (LarpCity's is
> `larp.exe`); its window title shows `VIctory-Best <version>` and the first line of its log `best build <version>
> (VIctory-Best build, not an official LarpCity release)`. Everything else (the `Larp\` folder, `settings.ini`, the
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
| 🟩 | **The program is `best.exe`, its window and log say VIctory-Best** | so that a build from here is not taken for an official LarpCity one (LarpCity asks that other builds be told apart). The `Larp\` folder, `data\`, `cache\` and the `LARP_*` switches stay LarpCity's, so a LarpCity folder updates in place. The NVIDIA driver profile names programs by file name: run `best.exe nv-profile --mb 2048` once (see below) |
| 🟩 | **The game's folder is read-only to the title** | the title could write into your copy of the game; its saves, caches and logs go to `data\` and `cache\` as before. The log says `the package folder is read-only to the title` at the start |
| 🟩 | **A ray-traced structure larger than the range the title gave it is built anyway** | the title updates a compacted structure in a range of the compacted size; once the layer's record of it had ended, each update became a full build larger than that range and was refused, at every update, for as long as the title kept it: an object with no ray-traced shadow or reflection (seen once in a 6-hour session; 4.6 MB against 3.1 MB). It is now built in a buffer of the layer's, under the same name, as LarpCity builds the structures of streamed resources. `LARP_RT_ASIDE=1` sends every structure that way, as a test |
| 🟩 | **Less card time per frame: four of LarpCity's open shader pull requests merged, and native 16-bit math on by default with an NVIDIA card** | the card is held up by the translated programs rather than by its clock or power (at ~11,000 draws a frame it reports 100 % busy at 2.8 GHz while drawing ~165 W of its 300 W). Merged from [larpcity/larp](https://github.com/larpcity/larp) pull requests, each by its author: [#3600](https://github.com/larpcity/larp/pull/3600) (subbon: the console's 16-bit float adds, subtracts and multiplies as native SM 6.2 `half` instead of widened to 32 bits and back; `LARP_FP16_FULL`, here on by default with an NVIDIA card, `0` turns it off), [#3458](https://github.com/larpcity/larp/pull/3458) (egemego: constant views read through root SRVs in one hop), [#1511](https://github.com/larpcity/larp/pull/1511) (yarraklar: needless zero-guards of the console's legacy multiplies dropped where analysis proves them so) and [#1509](https://github.com/larpcity/larp/pull/1509) (yarraklar: neighbouring 4-byte buffer reads joined into wide ones). The same scene, the same save: **8 % less card time a frame** (26.7 to 24.5 ms), the picture alike |
| 🟩 | **Loop-invariant work moved out of the translated shaders' loops** | merged from LarpCity pull request [#4536](https://github.com/larpcity/larp/pull/4536) (ExzoTikStyle): an instruction of a loop whose operands do not change in it (cheap arithmetic, reads of constant rows and tables the program cannot write) is computed once before the loop. Here its pass bit is `512` of `LARP_SHADER_OPT` (`511` = every pass but this one). The same scene, the same save: **a further 2.7 % less card time a frame** (24.7 to 24.0 ms), the picture alike; with the four pull requests above, about 10 % less than LarpCity's `main` |
| ⬜ | Merged, off by default: scoped buffer-copy barriers (`LARP_SCOPED_COPY_BARRIER=1`) | LarpCity pull request [#771](https://github.com/larpcity/larp/pull/771) (Bud-Open): buffer-only copies stop draining the render-target and depth stages. Its author tested it only on Linux (vkd3d-proton); here it could not be measured in the same scene, so it stays off as in the pull request |
| 🟩 | **A pad's presses keep the display awake** | Windows counts keyboard and mouse input as activity, but not a pad's (XInput, SDL, a DualSense over HID): on a pad alone the power plan turned the display off in the middle of play, about every 40 minutes in a 3-hour session (display timeout 15 minutes), while the game kept running; Alt+Tab brought the picture back. A pad pressed now resets the idle timers, at most every 10 s, as input does on the console. A pad left alone still lets the display time out |

## Download and play

Each [release](../../releases) has two zips, laid out exactly as LarpCity's:

| File | Use it when |
|---|---|
| `VIctory-Best-<version>-windows-nvidia-FULL.zip` | a first install: the whole `Larp\` folder (`configure.cmd`, `series-x.cmd`, `series-s.cmd`, `bin\best.exe`, `bin\shader-replace\`, `bin\dlss\`, `bin\fsr\`, `bin\D3D12\`, the Visual C++ runtime) |
| `VIctory-Best-<version>-windows-nvidia-UPDATE.zip` | updating a LarpCity or VIctory-Best `Larp\` folder: adds `bin\best.exe` and replaces `bin\shader-replace\` and the launch scripts (an old `bin\larp.exe` stays, unused); your `data\` (saves) and `cache\` stay |

1. Extract the FULL zip anywhere outside the game's folder.
2. Run `configure.cmd` once and pick the game's folder.
3. Once, from an Administrator PowerShell in `Larp\bin`: `.\best.exe nv-profile --mb 2048` (the driver's shader heap;
   also after updating from LarpCity or a VIctory-Best release before `v2026.12.10-best`: the driver's profile names
   `larp.exe`, not `best.exe`, and without it the card may be lost after the loading screen).
4. Run `series-x.cmd` (or `series-s.cmd` for 6-12 GB cards). The first start makes every shader and pipeline in the
   title's menu and loading screen; it takes a while once. DLSS, its mode, frame generation and the resolution are
   in the F10 menu.

Coming from LarpCity: extract the UPDATE zip over your install (into the folder that *contains* `Larp\`), and keep
your `cache\`. The merged shader pull requests change the translation, so the first start translates every shader
once more (about 17 minutes on a Ryzen 7 9800X3D); later updates translate only the shaders they change.

## Measured

One PC: Windows 11, Ryzen 7 9800X3D, 32 GB RAM, **GeForce RTX 5070 Ti 16 GB** (driver 621.24); Xbox Series build
v1.0.2.1 of the title, Series X profile, output 2560x1440.

| Settings | Result |
|---|---|
| A 6-hour session, DLSS at 0.75 (render 1920x1088), DLSS frame generation 2x, 2026-12-08 | 29.8 fps rendered (30 cap), ~60 shown; the 99th percentile frame 33.8 ms in half of the 5-second windows; card 11.1 GB, process 6-13 GB |
| A 4-hour session, DLSS Performance, ray tracing on, 2026-12-07 | 30.0 fps, 99th percentile 34.9 ms, process ~10.8 GB, card ~9.3 GB |
| LarpCity `main` past `v1.3.0` with the changes above, the same settings, 7 minutes in the world, 2026-12-09 | 29.8 fps, 99th percentile 33.8 ms; in the heaviest scene (~11,000 draws a frame) the card 100 % busy and 25-28 fps |
| Every ray-traced structure built in the layer's buffers (`LARP_RT_ASIDE=1`) against a normal run, 150 s in the world each, 2026-12-09 | 29.8 against 29.7 fps, 99th percentile 33.8 ms in both, no device error, lighting and shadows alike |
| The four shader pull requests and native 16-bit math against without them, the same house scene from the same save, `LARP_CARD_TIMES`, 21 pairs of 5-second windows, 2026-12-09 | **24.5 against 26.7 ms of card time a frame (-8 %)**; without the timing switch 30.0 fps, 99th percentile 33.7 ms, no error. The first start after the update translates every shader again (about 17 minutes) |
| Loop-invariant code motion ([#4536](https://github.com/larpcity/larp/pull/4536)) against without it, the same house scene from the same save, `LARP_CARD_TIMES`, 93 pairs of 5-second windows, 2026-12-09 | **24.0 against 24.7 ms of card time a frame (-2.7 %)**, the card busy 76 % against 79 % at 30 fps; the picture alike. The installed build without the timing switch: 29.7 fps, 99th percentile 33.8 ms |
| `LARP_HOST_FLOAT=1` (LarpCity's NVIDIA float forms) against without it, the same scene, 84 pairs, 2026-12-09 | 24.4 against 24.1 ms with 3 % more draws a frame: no gain, left off |
| Native 1440p (DLSS at 1.0 = DLAA), frame generation 2x, 80 minutes, 2026-12-07 | 28.9 fps rendered: the card is ~97 % busy, so it is the limit here; 99th percentile 35.8 ms; card 12.7 GB |

## Known issues

- **Short stops at scene changes**: about once every 4 minutes a frame of 100-400 ms (rarely up to 1.8 s), at camera
  cuts and when a new area streams in (the draws a frame jump from ~3,000 to ~11,000). Not the layer's heap
  creation (128 MiB heaps are made in 3-7 ms on this PC); not yet explained (LarpCity's
  [#3285](https://github.com/larpcity/larp/issues/3285) and [#3981](https://github.com/larpcity/larp/issues/3981)
  trace such stops to page-file reads).
- **Heavy scenes drop to 25-28 fps**: at ~11,000 draws a frame the card reports 100 % busy at its full 2.8 GHz,
  yet draws ~165 W of its 300 W and stays at about 50-55 °C. Its units are idle much of the time: the translated
  programs wait on memory and on the title's barriers between small dispatches (LarpCity's
  [#2975](https://github.com/larpcity/larp/issues/2975) has GPU counters: SMs issuing 12-18 % of the time). The
  shader changes above take about 10 % off; the rest is translator work. The title's own async compute does not help on
  NVIDIA (`LARP_SUBRENDER_WORKERS=5` keeps it, measured slower in [#2975](https://github.com/larpcity/larp/issues/2975)).
- Everything listed in LarpCity's own known issues ([docs/troubleshooting-and-crashes.md](docs/troubleshooting-and-crashes.md)).

## Building from source

```
cargo build --release --locked -p larp
```

with the pinned toolchain of `rust-toolchain.toml`. The replacement shaders are compiled by the build into
`target\shader-replace`; see [docs/README-larpcity.md](docs/README-larpcity.md#building-from-source) for the
runtime files a source build's `best.exe` (`target\release\best.exe`) needs beside it.

## Credits and license

GPL-3.0-or-later, see [LICENSE](LICENSE). All the work below the changes above is LarpCity's and its
contributors', CNF's `larp`, VIctory's by Marvisak and contributors, and the others credited in
[docs/README-larpcity.md](docs/README-larpcity.md#credits-contributors--license).
