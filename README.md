<p align="center"><img src="lokes-app/assets/lokes-1024.png" width="160" alt="Lokes"></p>

# Lokes

**Lokes** is a community-driven fork of **larp**, the compatibility layer that runs an Xbox Series title natively on Windows from files you supply. It is built on [LarpCity](README.larpcity.md) and takes fixes from Clancy, VODKA and many others, every one credited.

Our goal is simple: make it run as smoothly as possible on the hardware real players own. Right now that means **AMD**: Radeon RX 6000 and newer, Ryzen 5000 and newer, and especially **8 GB cards**, where every megabyte of VRAM counts. We are also working on bringing these improvements to **NVIDIA** cards.

**This repository contains no game files, code or assets.** You need your own copy of the game. Lokes is not affiliated with or endorsed by the game's developer or publisher.

## What Lokes adds

| Feature | What it does | Option (`options.ini`) |
|---|---|---|
| **Nitidez** | Our own anti-ghosting pass over generated frames (FSR's, and since 1.1 MVFG's at any time between two frames): trusts motion where both real frames agree, holds the ground (road, feet, wheels) inside both frames' colours | `nitidez = on` |
| **VRS by contrast and motion** | Variable rate shading (tier 2): pixel shaders run once per 2x2 where a tile is flat or moving fast | `vrs = on` / `forte` |
| **Small heaps** (1.1) | On cards under 10 GB, card memory is taken in heaps of 8 to 32 MB by piece size instead of 128 MB, so freed memory goes back to the system sooner | on under 10 GB (`LARP_SMALL_HEAPS=0`) |
| **MVFG side by side** (1.1) | The 2 to 5 frames generated between two real ones are worked out together, pass by pass: at 4x, 18 waits on the card instead of 52 | on (`LARP_MVFG_TOGETHER=0`) |
| **MVFG beside the game** (1.1) | The generated frames are made on a compute queue of their own while the card draws the title's next frame, not between two of them; the generator also reads its inputs a third to two thirds less | on with AMD cards (`LARP_MVFG_ASYNC=0`) |
| **Modo Turbo** (1.1) | Holds a real frame rate: turns VRS up (on, then forte) while frames fall short, and back when there is room; menus and loads are not judged | `turbo = 25` / `30` / `40` / `60`, or F10 |
| **VRAM pressure guard** | Past the card's budget, streamed textures drop one level until there is room again, instead of the driver paging the title's memory out | on by default (`LARP_VRAM_PRESSURE=0` turns it off) |
| **Faster 16-bit shader math** | f16 narrowing in 19-24 operations instead of 43, bit-identical for all 2^32 inputs | always |
| **Dynamic resolution** | Raises the upscaler's render size when the card has room, never below the one you chose | `resolucao_dinamica = 20` (target FPS) |
| **Raio-X** | Per-pass GPU timing in the log, to find what is heavy | `raio_x = on` |
| **Refusal yield** | A title thread refused memory again and again gives its core away, so streaming keeps up while driving | always (`LARP_REFUSAL_YIELD=0`) |
| **Rain fix** | Falling rain in free roam (VODKA / Enlil / KetcappDev) | `chuva = on` |
| **Ponte** | The fed graphics heap lives in CPU-mapped card memory (GPU_UPLOAD, needs Resizable BAR / SAM), with no copy-queue copies | on by default |
| **Refusal gate** | With the streaming pool full, the millions of asks a minute that cannot fit are refused before the title's lock is taken | on by default |
| **VRAM reservation** (1.1) | On cards up to 10 GB the title's memory is reserved with Windows, which moves it off the card last (from Clancy 1.10) | on by default (`LARP_VRAM_RESERVE=0`) |
| **Present queue** (1.1) | With frame generation, generated pictures are shown from a high-priority queue of their own instead of waiting behind the title's next frame | on with frame generation (`LARP_PRESENT_QUEUE=0`) |
| **Frame generation up to 6x** (1.1) | 2x through AMD's FSR; 3x to 6x through MVFG, larp's own generator that runs on any card | `frame_generation = 4x`, `frame_generator = auto` |
| **Lokes panel and F10** (1.1) | F9: a full size with the Lokes section, a Limit row (Shaders, VRAM, GPU or CPU) and CPU use. F10: VRS, Nitidez and Modo Turbo change while playing; "Record 60 s of fps" writes `logs\lokes-fps-*.csv` | F9 / F10 |
| **Launcher** (1.1) | A bay drawn on the card in real time, lit by your PC's own hour; the modes with the frame rate each one gave on your PC; every option explained, the main ones with a drawing; each session's frame rate from start to end, two of them side by side, and how it ended (closed, driver reset, PC powered off); a save backup before each session and several games side by side; a check-up of the PC and of the game's files, the key for each button the game shows, the shader cache on another drive, a zip ready to send when asking for help, update in one click | `Lokes.exe` |
| Tuned defaults | Stream budget by VRAM size, low-RAM mode on 16 GB PCs, recording thread priority, fat LTO + x86-64-v3 build | automatic |

## Requirements

- Windows 10/11 x64, a CPU with AVX2 (Ryzen 1000+, Intel 4th gen+)
- AMD Radeon RX 6000 or newer (RDNA 2+) is the tested target; NVIDIA works, with Clancy's NVIDIA-only fixes (RTX 50 render targets, HDR10 in DLSS FG, driver cache warm-up), not measured here
- 16 GB RAM, a pagefile of 32 GB or more
- Your own copy of the game (version 1.0.2.1)

## Building

Install Rust (rustup), Visual Studio Build Tools with the C++ x64 workload and the Windows SDK. Then, in PowerShell from the repository root:

```powershell
$env:RUSTFLAGS="-C target-cpu=x86-64-v3"
cargo build --release -p larp
```

The executable is `target\release\larp.exe` (`bin\Lokes.exe` in the package); keep `target\shader-replace` beside it. The package scripts and launcher (`launch.ps1`, `options.ini`, `series-s.cmd`) are in [`pacote/`](pacote/).

The first start after a translator change rebuilds every shader once (about 20-60 minutes on a 6-core CPU). Later starts reuse the cache.

## The Lokes app

`lokes-app/` is the launcher (Rust + egui).

![Play, at sunset](docs/shots/1-jogar.jpg)

- **Jogar**: the modes, with the frame rate each one gave in your own sessions, and the play button. While the shaders are made the night goes by outside, and the sun comes up when they are done.
- **Opções**: all of `options.ini`, with a search; beside each option, what it does, drawn for the main ones (`src/sketch.rs`).
- **Partidas**: the last sessions, their frame rate from start to end, the hitches, how each ended and why; two of them on one chart, with the options that changed between them.
- **Saves**: backups (one by itself before each session), and more than one game at a time.
- **Benchmark**: the VIrage route, and two runs pass by pass.
- **Ajuda**: the PC's check-up, the keyboard's keys for the pad's buttons, the folders, and a zip of the logs without your Windows user name.

The bay is drawn by the shaders in `lokes-app/cena/` from pictures of our own (`lokes-app/arte/baia.py`). It follows the PC's clock, its clouds change every day and its moon is as old as the real one. It stands still while the game runs, while another window is in front, and on every page but the first; where OpenGL 3.1 is missing a still picture takes its place.

| | |
|---|---|
| ![Night](docs/shots/2-noite.jpg) | ![The shaders being made](docs/shots/3-shaders.jpg) |
| ![Options](docs/shots/4-opcoes.jpg) | ![Sessions](docs/shots/5-partidas.jpg) |

```powershell
cd lokes-app
cargo build --release
```

Copy `target\release\Lokes.exe` into the package's folder, beside `series-s.cmd`.

## Credits

Lokes stands on the work of a whole community:

- **VIctory** (Marvisak and contributors): the original compatibility layer
- **larp (CNF)**, **LarpCity** and every contributor to them: the base of this fork ([their README](README.larpcity.md))
- **Clancy** (ka1qux and contributors): many fixes ported for AMD, VRAM and stability
- **VODKA** (skuza and contributors): rain fix, f16 narrowing, refusal yield, build settings
- **Enlil / KetcappDev**: the original rain fix
- Everyone who shared fixes, tests and logs

Every adapted piece names its source in its commit and in [`pacote/CREDITOS.txt`](pacote/CREDITOS.txt).

## License

GPL-3.0-or-later, as the projects it is built on ([LICENSE](LICENSE), [NOTICE](NOTICE)). Any build we share comes with its complete source.
