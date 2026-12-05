<div align="center">

# VIctory-Best

**An Xbox Series compatibility layer for Windows, tuned for NVIDIA GeForce RTX**

![Built for NVIDIA RTX](https://img.shields.io/badge/built%20for-GeForce%20RTX-76B900?style=for-the-badge&logo=nvidia&logoColor=white)
![DLSS](https://img.shields.io/badge/DLSS-Super%20Resolution%20%2B%20Frame%20Generation-76B900?style=for-the-badge)
![Direct3D 12](https://img.shields.io/badge/Direct3D-12-1f1f1f?style=for-the-badge)
![Rust](https://img.shields.io/badge/Rust-pinned%20toolchain-1f1f1f?style=for-the-badge&logo=rust&logoColor=white)
![License](https://img.shields.io/badge/license-GPL--3.0-76B900?style=for-the-badge)

</div>

---

VIctory-Best runs an Xbox Series title natively on Windows from files **you** supply: it loads the console
build, provides the system services it calls, and translates its GPU work and native shader code to Direct3D 12.
It is a fork of [VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA) (the *foxhound* line of
[VIctory](https://github.com/Marvisak/VIctory)), brought up to its 2026-12-01 state (`b97efa76`, with **hardware
ray tracing**), with fixes and features tested on an RTX 50-series card. It is tuned for the **Series X profile with native 1440p output**.

> **This repository contains no game files, code or assets.** You need your own legally obtained copy of the
> title. This project is not affiliated with or endorsed by the title's developer or publisher, nor by NVIDIA.
> NVIDIA's DLSS files are downloaded from NVIDIA by a script and are never part of this repository.
> See [docs/asset-policy.md](docs/asset-policy.md).

## What this fork adds

| | Change | Why |
|---|---|---|
| 🟩 | **Read-only game folder** | the title can no longer write into your dump; saves, caches and logs go elsewhere |
| 🟩 | **High-performance GPU picked** | on PCs with an integrated GPU beside the RTX card, the layer runs on the RTX card |
| 🟩 | **Console early-depth test off** | character faces were left out with it on |
| 🟩 | **`VICTORY_WAVE_WIDE=last`** (until 2026-12-05; since then VIctory-NVIDIA's `VICTORY_WAVE_WIDE_FALLBACK`, on by default, does the same and more) | 20 more compute programs written for 64-lane waves now run on NVIDIA's 32-lane waves (hair shadows, particles, decal trails) |
| 🟩 | **Ray tracing, lite mode** (`VICTORY_RT_LITE=1`) | the title's ray-traced shadows and reflections, with the light estimate for the indirect light: the costliest rays left out |
| 🟩 | **Native 16-bit buffer stores** | Shader Model 6.2 16-bit stores instead of pairs of atomics |
| 🟩 | **mimalloc** in release builds | the submitting thread spent 6 % of its time in the system heap, now about 1 % |
| 🟩 | **`VICTORY_DISASM_MATCH`** | diagnostics: the native code of chosen shader containers |
| 🟩 | **Textures checked in every 64 KiB block, for as long as shown** (`VICTORY_DENSE_PRINT`, `VICTORY_RECHECK_FOREVER`) | the title fills some textures after their upload: patches of other textures' blocks on shirts, faces and caps |
| 🟩 | **Textures that waited for ever get made** (`VICTORY_WAIT_AGAIN`) | hundreds of textures read by index alone never got a copy on the card: black, or nothing for leaves and smoke |
| 🟩 | **A slot keeps its old texture while the new one uploads** (`VICTORY_KEEP_SHOWN=2`) | no black frame when the title swaps a texture |
| 🟩 | **The card's rule decides which idle textures go** (`VICTORY_HOST_TEXTURE_SWEEP=0`) | on a 32 GB PC the PC's rule kept every texture: the card filled past its budget and new textures waited (grey smoke, black ground, untextured people) |
| 🟩 | **Textures wanted again soon are kept** (`VICTORY_TEXTURE_HOT_MS`) | bushes a cutscene cuts back to went and came back over and over: black flicker |
| 🟩 | **Texture slot eviction off** (`VICTORY_SLOT_EVICT=0`) | on a card the texture queue fills, it ran all the time and slots let go read black |
| 🟩 | **The weather particles' program runs** (an LDS atomic addition of negated data as a compare-exchange loop) | the card's compiler refused it with "out of memory" in every run, so the weather particles never updated; now every program of the title has its pipeline |
| 🟩 | **Write guards keep off thread stacks** | a block guarded under a task running on it took the process down with nothing logged |
| 🟩 | **The present no longer locks itself** | a hang when the two-plane composer could not be made |
| 🟩 | **`victory.exe play` (a double click) has the launcher's settings** | the built-in start lacked the texture fixes |
| 🟩 | **A NaN pixel colour is written as it is** (the HDR range clamp gave it the largest value) | bright red specks all over dark police uniforms and shirts (upstream issue #2057) |
| 🟩 | **The texture pass takes 8 ms of a frame** (`VICTORY_TEXSPK_PASS_MS=8`, as `victory.exe play`) | with commit to spare, textures arrive in time without lengthening busy frames |
| 🟩 | **Indirect mesh dispatches of X alone run as (X, 1, 1)**, as the console reads them (VIctory-NVIDIA `216bca96` by invismann) | the terrain's tessellation asks for (X, 0, 0), which D3D12 runs as nothing: the near ground was black (sand and dirt on the islands). Outdoors 35-55 such dispatches a frame on average, up to 151 |
| 🟩 | **BC7 textures streamed through DirectStorage decoded as Microsoft's decoder does** (the BCPack dictionary's indices, VIctory-NVIDIA `f9de61c5`) | every index of a dictionary entry sat one pixel off, and every block predicted from such a block was wrong too: 73 % of the BC7 blocks the title streams (14.3 million of 19.5 million in a 6-minute run) |
| 🟩 | **The water near local lights is lit** (the shader translator keeps a skip around a loop that, with no lane left, would never end: it now follows VCC) | dark squares on the water near boats, bridges and the packages' lights: the tiles near a light got no output and kept an older frame's |
| 🟩 | **A long stall no longer ends the game** (the title's own watchdog is told to quit; VIctory-NVIDIA `aee4c45a` by icdmkg2) | after 30 s without a frame (loading, or making shaders on a slower PC) the title wrote to address 0 and closed (`+0x23cf683`) |
| 🟩 | **Lite version** (`victory-lite.exe`, or `victory.exe play --lite`) | for 16 GB of RAM and 4-8 GB cards: the Series S profile at 30 fps, see [Lite version](#lite-version-16-gb-of-ram-4-8-gb-cards) |
| 🟩 | **The first start of each new version makes every shader before the game, by itself** (VIctory-NVIDIA `866b068c` by igoroliveiradevv and `9d07ae5f` by Yumaste, here on every first start, not only with frame generation; of the pipelines of earlier runs only those used, when the list holds 1000 or more: `ddcea18c` by Gauss999, `32b38669` by trustno1-coder) | a shader made for the first time in play stops the picture, and past 30 s the title ends itself; until now only F1 > PRELOAD SHADERS made them ahead |
| 🟩 | **A warning at the start when RAM and page file are too small** (under 52 GB together; the lite version under 44 GB, measured), and the shader-model check asks the card the game runs on (VIctory-NVIDIA `f5dbdcb0` by kp, from foxhound by readmet3xt-lab) | when Windows runs out of memory the title stops; on laptops Windows' first GPU is often the integrated one, whose answer could stop a start the RTX card would run |
| 🟩 | **A progress window for the preload**, with "Skip: compile while playing" and "Cancel" (as foxhound and VIctory-NVIDIA's launcher show it) | a double click showed only a console for the minutes the first start of a new version takes; Skip starts the game at once and the next start goes on |
| 🟩 | **No DLAA on the Series S profile**: its 1920x1080 picture runs at DLSS quality, the game's own 1280x720 (VIctory-NVIDIA `de218156`, `e221b34c` by Nick Bell, `8d520acf` by Manley.B) | the Series S game has no memory room for a 1920x1080 scene: it stopped during the boot screens at every start (`0x80000003` at `+0x2219650`), and once saved in F1 (SERIES S PICTURE 1920X1080) at every start after; also Series X with a 2160p output |
| 🟩 | **Frame generation stays on beside a video in the world** (VIctory-NVIDIA `9e61270f` by trustno1-coder) | a television or screen playing a Bink video kept frame generation off for as long as it played, during ordinary play; now only a full-screen movie (no 3D scene upscaled in the last 250 ms) turns it off |
| 🟩 | **A lost graphics card says why in the log** (VIctory-NVIDIA `a5a0f331` by trustno1-coder) | when the driver removes or resets the card (`0x887A0005`, "the GPU device instance has been suspended"), the log ends with `device removed: <reason>` and the faulting address the driver kept; before, a release build's log stopped at the first failing call (often `no shared buffer`) with no reason |
| 🟩 | **The title's motion blur is left out by default** (as ProjectLeonida/mandy `504ea0e41` and voidopcode/vilocity `a0aa988`) | its tile passes paste blocks of an older picture over the screen at some camera cuts and turns; its first pass, the downsample (`CS_MotionBlurDownSample*`, four programs), is left out, so the later passes blur nothing. `--set VICTORY_MOTION_BLUR=1` keeps it |
| 🟩 | **Hardware ray tracing** (VIctory-NVIDIA `b97efa76`, its PR #3706 by dyshay: DXR 1.1 structures built for the title's `XboxBvhBuilder` calls, the shaders' walks through them lifted to `RayQuery`) | F1 **RAY TRACING** (or `VICTORY_BVH_BUILDER=1`) now runs on the card's ray tracing cores where it has DXR 1.1: on the RTX 5070 Ti 14 programs' walks all lifted, about 8,000 bottom-level and 5 top-level structures live. `VICTORY_RT_HARDWARE=0` keeps the old walk in compute shaders |
| 🟩 | **The culling of pre-skinned meshlets against the last frame is left out** (`meshlet_culling:CS_BatchCullPreSkinnedMeshlets_Prev`) | since the merge above the card hung in it (`0x887A0006`) within about two minutes in 6 of 9 runs, ray tracing on and off; without it no hang in 5 runs of 5-8 minutes and the characters whole (the culling against the current frame still runs). Why it hangs is not known yet. `--set VICTORY_SKINNED_PREV_CULL=1` keeps it |
| 🟩 | **`victory run` can take the `victory play` defaults** (`VICTORY_PLAY_DEFAULTS=1`) | a launcher that sets fewer switches than `play` got another shader cache key than the preload: every shader translated again and 2,300 pipelines compiled while playing, the first minutes at under 1 fps |
## Measured

One PC: Windows 11, Ryzen 7 9800X3D, 32 GB RAM, **GeForce RTX 5070 Ti 16 GB**; Xbox Series build v1.0.2.1 of the
title, Series X profile, native 2560x1440 output, DLSS Quality, release build.

| | Frame rate |
|---|---|
| Without ray tracing, the console's 30 fps cap (`VICTORY_FRAME_INTERVAL_MS=33.333`), opening scenes | **30 fps steady**: median frame 33.3 ms, p99 34.1 ms, 0.03 % of frames over 100 ms (6 minutes, 2026-11-30) |
| Without ray tracing, open world | 20-30 fps by the scene (7,000-12,000 draws a frame) |
| DLSS Frame Generation 2x | 50-65 fps shown (25-34 rendered) |
| Ray tracing, lite mode | 20-25 fps once the scene's structures are built; the first 2-5 minutes in a new place are slow (before 2026-12-05) |
| Without ray tracing, opening scenes, after the merge of 2026-12-05 | **30.3 fps**: median 33.2 ms, p99 37.0 ms, 0.5 % of frames over 50 ms (two runs of 4 minutes in the world) |
| Hardware ray tracing (F1 RAY TRACING), opening scenes, 2026-12-05 | **22-26 fps**: median 44-37 ms, p99 52-72 ms; 20 fps in the crowded prison hall (11,000 draws), 28 in the office; memory is tight (below) |

The first start of each new `victory.exe` makes every shader before the game, by itself, in a **"Getting ready"
window** with the step, a bar and the time left: on the PC above **0.9 min** with nothing made yet (a new player), **9.4 min** after an update on a PC with many
earlier runs (the 4,552 pipelines they used, and 2,400 slow ones that would otherwise stutter in play); longer on a
slower CPU. **Skip: compile while playing** starts the game at once, **Cancel** does not start it; either way what is
done is kept, and the next start goes on from there. Without the preload: `victory.exe play --set
VICTORY_AUTO_PRELOAD=0`; without the window (the console alone): `VICTORY_PRELOAD_WINDOW=0`. The game's own pipelines still make the first minutes stutter a
little.

The game window must be the window in front: a window in the background was held at about 14 fps (Present
waits) by the system or the driver, not by the layer.

## Lite version: 16 GB of RAM, 4-8 GB cards

For PCs with **16 GB of RAM** and cards with **4 to 8 GB** (RTX 3050, 4050, 4060 laptops and the like), where the
game ran out of memory or stopped in missions and gunfights.

**Turn it on**

1. Download **`victory-lite.exe`** from the [latest release](https://github.com/fasolka092/VIctory-Best/releases)
   and put it beside `game_scarlett_master.exe` in the folder of your own dump. It is the same program as
   `victory.exe`: the word "lite" in its name turns the profile on.
2. Double-click it. From a command line: `victory.exe play --lite` does the same.

**What it changes**

- The title's **Series S** profile: the game sizes its scene and its memory for the smaller console (1280x720
  inside, taken to 1920x1080 by DLSS; without NVIDIA's files, by the game's own upscaler).
- A **30 fps cap**, the console's pace.
- **No frame generation** (it would take 1.5-2 GB of the card's memory); F1 can still turn it on.
- Its F1 settings are kept apart, in `%LOCALAPPDATA%\victory\victory-lite-settings.txt`; the full version keeps
  its own.
- The picture sizes F1 offers are 1280x720 (the default) down to 640x360; the smaller ones are faster but
  blurrier, with ghosting and wrong lights at 360p. 1920x1080 (DLAA) is gone: the Series S game stops at the start
  with it, and a saved 1080 now runs at 1280x720.
- Everything else, every fix in the table above, is the full version's.

**On a 16 GB PC**

1. **A page file**, the one step it cannot take for you (it needs an administrator and a restart of Windows):
   System Properties > Advanced > Performance > Settings > Advanced > Virtual memory: a page file of **at least
   28 GB** (32 GB to be safe) on an SSD with that much room (RAM and page file together 44 GB or more), or
   "Automatically manage" with that much room free; then restart. Without it the game runs out of memory, whatever
   the settings. Each start checks it and says so in its console, with what to click. Measured: the lite version's
   process committed 27-30 GB in the world and 32 GB at most, Windows' commit rose by 36.5 GB at most with the
   driver's share.
2. **Close other programs**, the web browser above all.
3. **The shaders are made by itself**, at the first start of each version, before the game, in the "Getting ready"
   window: a few minutes on a laptop CPU (Skip or Cancel keep what is done). A shader made for the first time in the middle of a mission
   would stop the picture.

Measured on one PC (RTX 5070 Ti, 32 GB), started as `victory-lite.exe`, 6.5-8 minutes over the opening and a boat
ride: **30.4-30.5 fps steady**, p99 34.3-35.8 ms, 0.02-0.05 % of frames over 100 ms, textures in time (0.5 frames
late on average), no crash. **Not tried on a real 3050 or 4050, nor on a 16 GB PC:** if it fails there, open an issue with
the log (its path is printed at the start, in `%LOCALAPPDATA%\victory\logs`).

## What you need

- Windows 10 or 11 (x64), a CPU with AVX2, **32 GB of RAM** or more (16 GB: the
  [lite version](#lite-version-16-gb-of-ram-4-8-gb-cards)), an SSD.
- An **NVIDIA GeForce RTX** GPU with a recent driver (RTX 40 or later for Frame Generation, with
  hardware-accelerated GPU scheduling on; RTX 50 for more than 2 frames shown per frame rendered). Any
  Direct3D 12 GPU with Shader Model 6.6 and mesh shaders runs the layer without DLSS.
- **Your own dump** of the title's Xbox Series build v1.0.2.1 (the folder with `game_scarlett_master.exe`).
- [Rust](https://rustup.rs) (the toolchain is pinned in `rust-toolchain.toml`) and the **Visual Studio Build
  Tools** with "Desktop development with C++".

## Build

```powershell
git clone https://github.com/fasolka092/VIctory-Best
cd VIctory-Best
cargo build --release --locked -p victory
```

Diagnostics build (frame timelines, captures, GPU timing):
`cargo build --locked --profile diag -p victory --features diagnostics`.

## Set up

1. **Point it at your copy.** Copy `victory.example.toml` to `victory.toml` (git-ignored) and set `game_dir`.
   Keep your files **outside** this repository.
2. **DLSS (recommended on RTX).** Run `Get-NVIDIA-DLSS.cmd` once: it downloads NVIDIA's Streamline files (about
   70 MB) from NVIDIA's GitHub into `nvidia-sdk\`. Without them the title runs with its own upscaling.
3. **Translate the shaders ahead** (a few minutes, once per build; `victory.exe play` does it by itself at the first
   start of a new build):

   ```powershell
   $env:VICTORY_HOST_WAVE = '32'   # NVIDIA runs 32-lane waves
   target\release\victory.exe shaders
   ```
4. **32 GB of RAM: give Windows a larger page file.** The title commits nearly all of a 32 GB PC's memory; with
   Windows' own page file it leaves under 1.5 GB of commit at times, and the layer then sends textures at 16 MB a
   frame to stay clear of an out-of-memory crash: models in cutscenes show white for seconds after a cut. A fixed
   page file of 32-48 GB on a second SSD (System Properties > Advanced > Performance > Virtual memory; restart)
   left 13-16 GB of commit, and the textures of a cut arrived in time (169 frames late at worst before, 98 after).
   It is a reserve: the page file was hardly written to (under 1 GB).

## Run

```powershell
.\scripts\play-foxhound.ps1 -Exe 'D:\MyDump\game_scarlett_master.exe'
```

| Option | What |
|---|---|
| `-FrameGen` / `-FrameGenX 3` | DLSS Frame Generation, 2 to 6 frames shown per frame rendered |
| `-Dlss off\|dlaa\|quality\|balanced\|performance` | DLSS Super Resolution mode |
| `-SeriesS` | Series S profile: lower resolution, faster |
| `-More @{VICTORY_FRAME_INTERVAL_MS='33.333'}` | a steady 30 fps cap with the title's own 30 fps timing, as the console (recommended) |
| `-More @{VICTORY_FRAME_INTERVAL_MS='25'}` | the title's own 40 fps mode: its game time follows the real frame time up to 40 fps (at its stock 30 setting it counts at least 1/30 s per frame) |
| `-More @{VICTORY_BVH_BUILDER='1'; VICTORY_RT_LITE='1'}` | ray tracing, lite mode |
| `-More @{VICTORY_BVH_BUILDER='1'}` | ray tracing, all of it: on the card's ray tracing cores where it has DXR 1.1 (`VICTORY_HW_RT=1` is set by itself), in compute shaders elsewhere |
| `-More @{VICTORY_BVH_BUILDER='1'; VICTORY_RT_HARDWARE='0'}` | ray tracing in compute shaders even on an RTX card (slowest) |

In the game: **F1** opens the settings menu (DLSS, frame generation, frame rate cap; saved to
`victory-settings.txt`), **F3** shows statistics. Each run writes a log to `%LOCALAPPDATA%\victory\logs`.

## Known issues

- Hardware ray tracing is new here (2026-12-05) and measured on one PC only: 22-26 fps on an RTX 5070 Ti with 32 GB,
  with stutter (a quarter of the frames over 50 ms) where memory runs short; the PC's memory is nearly all taken
  (the process holds about 35 GB with the page file) and the card's 16 GB are full. Cards without DXR 1.1 run the
  older walk in compute shaders, slow in the first minutes in a new place.
- The culling of pre-skinned meshlets against the last frame is left out, as the card hung in it (see the fixes
  above); the cause is still looked for.
- The layer's own CPU work per frame (keeping the title's memory and the GPU's in step) sets the frame rate; the
  GPU is idle for part of each frame.
- In cutscenes a model may show white for 2-4 seconds before its textures arrive on a 32 GB PC with Windows' own page
  file (see Set up, step 4); in crowded shots (the beach) it may still take a second or two.
- The black ground up close is fixed (2026-11-30); a black texture elsewhere now and then is not ruled out yet.
- For a moment at some camera cuts, blocks of an older picture lay over the screen: the title's motion blur is left out
  since 2026-12-05 for that (see the fixes above); our own runs did not catch the blocks with or without it.
- A face in a cutscene may still show coloured blocks in some runs.
- The title takes nearly all of a 32 GB PC's memory.

## How it works

[docs/architecture.md](docs/architecture.md) (the layer's parts), [docs/findings.md](docs/findings.md)
(measurements), [docs/dlss.md](docs/dlss.md) (DLSS and Frame Generation),
[docs/fork-ray-tracing.md](docs/fork-ray-tracing.md) (ray tracing), [docs/replay.md](docs/replay.md)
(recording and replaying a frame), [docs/README-victory-nvidia.md](docs/README-victory-nvidia.md) and
[docs/README-foxhound.md](docs/README-foxhound.md) (the READMEs of the trees this one comes from).

## Credits

A tree of other people's work with a little more on top; the history is kept, and commits taken from elsewhere
name their source.

- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and its contributors: the loader, the runtime
  services, the Direct3D 12 back end and the shader recompiler.
- **[trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)** and
  **[readmet3xt-lab/foxhound](https://github.com/readmet3xt-lab/foxhound)**: DLSS, Frame Generation, the F1 menu,
  the NVIDIA tuning this fork starts from.
- **[fxceless/victory-fork](https://github.com/fxceless/victory-fork)**, **[avatarmanz/VIctory-7900XTX](https://github.com/avatarmanz/VIctory-7900XTX)**,
  **[codec-d/cool_fox](https://github.com/codec-d/cool_fox)**, **[DexNom/VIctory](https://github.com/DexNom/VIctory)**,
  **[Belobug/VIctory-Belobug-AMD](https://github.com/Belobug/VIctory-Belobug-AMD)**, and the people whose pull
  requests they carry.
- **[ProjectLeonida/mandy](https://github.com/ProjectLeonida/mandy)**: where the cause of the black ground was
  found; read, not merged.
- [mimalloc](https://github.com/microsoft/mimalloc) (MIT) as the allocator of release builds.
- NVIDIA DLSS, Frame Generation and Reflex through NVIDIA's
  [Streamline SDK](https://github.com/NVIDIA-RTX/Streamline), downloaded by the user under NVIDIA's licence.

## License

[GPL-3.0](LICENSE), as VIctory.
