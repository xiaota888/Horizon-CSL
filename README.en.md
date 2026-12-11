<h1 align="center">Horizon CSL</h1>

<p align="center"><strong>A native Rust client texture loader for Horizon</strong></p>

<p align="center">
  <a href="https://github.com/xiaota888/Horizon-CSL/releases/tag/v0.3.0-alpha.1"><img src="https://img.shields.io/badge/Version-0.3.0--alpha.1-b25a7a?style=flat-square&amp;labelColor=4f5152" alt="Version 0.3.0-alpha.1 (pre-release)"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--only-4076a4?style=flat-square&amp;labelColor=4f5152" alt="License GPL-3.0-only"></a>
  <a href="BUILD.md"><img src="https://img.shields.io/badge/Minecraft-26.3-4f806a?style=flat-square&amp;labelColor=4f5152" alt="Minecraft Java 26.3"></a>
  <a href="https://playhorizon.dev/"><img src="https://img.shields.io/badge/Loader-Horizon-9b6e2e?style=flat-square&amp;labelColor=4f5152" alt="Horizon Loader"></a>
  <a href="BUILD.md"><img src="https://img.shields.io/badge/Rust-1.99.1-a76015?style=flat-square&amp;labelColor=4f5152" alt="Build toolchain Rust 1.99.1"></a>
</p>

<p align="center"><a href="README.md">简体中文</a> · <strong>English</strong></p>

[Install and upgrade](#installation-and-upgrades) · [Features](#features) · [Providers and configuration](#providers-and-configuration) · [Known limitations](#known-limitations) · [Build and verification](#build-and-verification) · [Contact](#feedback-and-contact)

Horizon CSL brings player skins, capes, separate Elytra wings, and player head textures to Horizon. It follows Java CustomSkinLoader v15.1, supports verified skin-server protocols and local PNGs, and can reuse compatible CSL configurations.

![A player wearing a custom cape in a Horizon single-player world on Windows](docs/media/alpha.1-cape.webp)

<sub>In-game capture from the pinned Horizon build · Custom cape in a Windows single-player world</sub>

## Version and status

> [!IMPORTANT]
> **0.3.0-alpha.1 is now available as a public Alpha pre-release for testers.** Overall universal-package acceptance is **PARTIAL_SUCCESS**: Windows has passing in-game evidence; Linux world entry and skin/cape display remain unverified. The Horizon LAN sender can still omit component 72 from player head items, which blocks the RC. [Download Alpha.1](https://github.com/xiaota888/Horizon-CSL/releases/tag/v0.3.0-alpha.1) · [Pre-release notes](https://github.com/xiaota888/Horizon-CSL/releases/tag/v0.3.0-alpha.1#user-content-english) · [Known limitations](#known-limitations)

Alpha.1 fixes two reproducible issues. An approved, uniquely matched auto-discovered Java provider keeps its startup settings when ordinary Loader options are edited during play and applies the new values after restart. A valid animated cape shows the first physical frame of its PNG when its residency budget is exhausted, and a later refresh can request budget again. [Changelog](CHANGELOG.en.md)

## Installation and upgrades

### Supported environments

Use the **official Horizon Launcher**, **Minecraft Java 26.3**, **Native API 0.2**, and pinned Horizon build **`f1bb66f353cf67f2aa4665293fc75c8d91186fc7`**. Fabric, Forge, and NeoForge instances use the separate Java CustomSkinLoader distribution. [Horizon website](https://playhorizon.dev/) · [Build guide](BUILD.md)

| Environment | Alpha pre-release verification |
| --- | --- |
| Windows x64 | Pinned SDK check, HMOD packaging, official Launcher Native Build, and a single-player in-game check passed |
| Ubuntu WSL2 x86_64 | The same universal HMOD passed the official Launcher Native Build and resource registration. Linux startup encountered missing vanilla host resources; subsequent official preparation exited with code 1 because `multi-noise biome parameter tables` were missing. No world was entered; skin and cape display have not been tested |
| Native Linux with hardware Vulkan, macOS, mobile, and other launchers | Equivalent in-game verification is pending. See below for the status of NCLR Native and WASM |

### Install

1. Create or clone a test instance in the official Launcher with the Minecraft and Horizon builds listed above.
2. Download the Alpha.1 [universal HMOD: Horizon-CSL-0.3.0-alpha.1.hmod](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.3.0-alpha.1/Horizon-CSL-0.3.0-alpha.1.hmod) (the same file for Windows and Linux) and verify its SHA-256 against [SHA256SUMS.txt](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.3.0-alpha.1/SHA256SUMS.txt). The [source ZIP](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.3.0-alpha.1/Horizon-CSL-0.3.0-alpha.1-source.zip) is available for review or local builds.
3. Open **Mods** in the instance, import the `.hmod`, and enable it. Verify the source, approve native code when prompted, and run **Native Build**. The HMOD contains source code, which the Launcher compiles for your platform with the pinned SDK.
4. Start the instance and check skins and capes in a single-player world. The first lookup creates `CustomSkinLoader/CustomSkinLoader.json` under the instance player directory. [Configuration reference](docs/configuration.md)

Open **Options → Mods → Horizon CSL → Config** in-game. **Capes** and **Transparent skin** offer **Use JSON setting / Enabled / Disabled**. Overrides are saved and applied while running; the original JSON is preserved. Source order and permissions remain in the configuration file.

### Upgrade from Preview.2 or roll back

1. Close the game. Back up the instance or make a copy for testing. Keep the old HMOD, `CustomSkinLoader/`, and any `caches/horizon-csl/` data you want to retain.
2. Disable the old CSL package in the test instance, import the target HMOD, and rerun **Native Build**. Compatible configurations retain source order, disabled entries, extension fields, and explicitly empty lists. Java Worker installation, versions, dependencies, and source options apply after restart. Disabling or removing an entry, or revoking its approval, can invalidate the old source while the game is running.
3. To roll back, close the instance, restore the backup and previous HMOD, and rerun **Native Build** for the previous version. [Configuration and recovery](docs/configuration.md) · [Java Worker guide](docs/java-worker.md)

## Features

| Feature | Behavior and verification |
| --- | --- |
| Player skins and HD textures | Handles supported PNG layouts, wide and slim models, and skin transparency. The pinned Windows Launcher recorded a 2048 × 2048 texture upload. Atlas budgets govern residency and fallback |
| Capes and Elytra | Supports verified static cape layouts and bounded `.mcmeta` frame layouts. A Windows single-player run showed two cape frames. Earlier footage shows custom local Elytra wings. Wings and capes have separate texture slots |
| Player heads | Resolves block and item profiles, including the U+0020 single-space name used by legacy Authlib. Item rendering depends on the host receiving the full `minecraft:profile` component |
| Profiles and caching | Checks UUIDs, signatures, and source policy for each slot, merges valid results, deduplicates asynchronous requests, and discards stale results. Supports HTTP caching and optional trusted Java ProfileCache imports |
| Resource packs and atlas | Earlier verification covers stacked packs, reloads, and atlas cleanup. Texture preparation runs outside the render path. Results are checked against the session, configuration generation, and player texture revision |
| Provider extensions | Supports declarative schema 1 `ProviderPlugins` and locally reviewed and approved Java JARs or ZIPs that implement the supported SPI. The optional Java Worker is installed separately and uses Java 21 |

### How textures are loaded

```mermaid
flowchart TD
  host["Horizon client captures player profiles"] --> snapshot["Identity and texture property snapshot"]
  snapshot --> resolve["Background resolver queries sources in order"]
  inputs["Local PNGs, skin servers, and optional Java providers"] --> resolve
  resolve --> prepare["Check Profile identity and slot sources, then decode PNGs"]
  prepare --> gate["Client checks the session, config generation, and texture revision"]
  gate --> render["Atlas and rendering for players, faces, and heads"]
```

[Threading and resource lifecycle](docs/architecture.md) · [Java v15.1 behavior comparison](docs/compatibility.md)

## Providers and configuration

Edit `CustomSkinLoader/CustomSkinLoader.json` under the instance player directory. The `loadlist` array defines source order, and `enabled: false` disables an entry. If a configuration edit cannot be loaded, the client keeps the last valid configuration. [Configuration reference](docs/configuration.md) · [Default source file](docs/CustomSkinLoader.default.json)

<details>
<summary>11 default providers in lookup order</summary>

| Order | Provider | Protocol |
| --- | --- | --- |
| 1 | GameProfile | GameProfile |
| 2 | Mojang | MojangAPI |
| 3 | LittleSkin | CustomSkinAPI |
| 4 | BlessingSkin | CustomSkinAPI |
| 5 | ElyBy | ElyByAPI |
| 6 | TLauncher | ElyByAPI |
| 7 | GlitchlessGames | ElyByAPI |
| 8 | LocalSkin | Legacy |
| 9 | MinecraftCapes | MinecraftCapesAPI |
| 10 | OptiFine | Legacy |
| 11 | CloakPlus | Legacy |

</details>

- **Local textures.** Place PNGs named after the player in `skins/`, `capes/`, or `elytras/` under `CustomSkinLoader/LocalSkin/`. Move `LocalSkin` in the list to set its priority. [Local paths and source examples](docs/configuration.md#本地纹理与-extralist)
- **Skin servers.** Use the HTTPS API root published by the service. Profile responses and PNGs need to follow the selected protocol. Custom entries can also use `CustomSkinAPIPlus`, `UniSkinAPI`, `WynntilsAPI`, or a registered `provider:<id>`. The default ElyBy and CloakPlus HTTP endpoints each require exact authorization. DNS, service availability, and local access policy can affect results. [Integration and declarative providers](docs/configuration.md#皮肤站接入与缓存)
- **Source imports.** Place a `.json` or `.txt` file containing one source object in `ExtraList/`. A successful configuration save marks the original as `.imported`. Trusted Java extensions use a separate Worker and local approval. [ExtraList configuration](docs/configuration.md#本地纹理与-extralist) · [Trusted Java providers](docs/java-worker.md)
- **Caches.** The HTTP cache lives in `caches/horizon-csl/`. POST requests bypass it. Enable `enableLocalProfileCache`, which defaults to off, to fall back to trusted profiles under the current policy. Java ProfileCache imports verify each slot's source and preserve the originals. [Cache locations and cleanup](docs/configuration.md#皮肤站接入与缓存)

## Known limitations

> [!WARNING]
> **The Horizon LAN sender can omit `minecraft:profile` (component 72) from player head items.** Players may see the default head. An isolated patched sender passed receipt, vanilla Java 26.3 decoding, and head rendering checks. End-to-end verification is pending on an official Horizon release containing the fix. [Upstream fix !21313](https://gitlab.com/horizon-rust/horizon/-/merge_requests/21313) · [Official Horizon release catalog](https://dl.playhorizon.dev/catalog.json)

| Area | Evidence and coverage gaps |
| --- | --- |
| Secure Profile and Tab | The pinned Launcher verified signatures from a live authenticated roster, and a screenshot shows a Tab avatar. The live rejection path still needs authorized negative samples. The connection between the signed skin and the rendered Tab pixels remains unconfirmed, and further attempts have stopped |
| Official signed Elytra | Earlier footage shows custom local wings. Two live rosters lacked an Elytra slot. A genuine Mojang-signed positive sample with a separate Elytra texture is still needed |
| Java v15.1 production compatibility | Controlled JAR/ZIP and synthetic-cache tests exist. Traceable historical production ProfileCache originals, authorized third-party production SPI archives, and real callback evidence are still needed. The current integration uses a separate Worker per provider |
| GPU memory | In the controlled RTX 5070 Ti rerun, median phase-aligned WDDM dedicated process memory increased by **78.70 MiB**. All tracked Vulkan objects and bound device memory were released. The cause of the increase and physical VRAM reclamation remain unresolved. Further attempts have stopped |
| Launcher and Worker boundaries | NCLR Native/WASM verification is paused pending an upstream reply. The Windows AppContainer/LPAC isolation approach is paused. Same-directory hard linking was denied in the isolated MXC copy and related attempts stopped. Production Worker changes take effect on restart, and live migration is disabled |
| Cape budget and sidecar interaction | If the budget is exhausted on first load and the same PNG's `.mcmeta` sidecar later becomes denied or temporarily unavailable, the full sheet may replace the first-frame fallback. This sequence was identified by static review and still needs reproduction |

Linux in-game acceptance is blocked by host resource preparation; the evidence does not establish an HMOD defect. In-game checks on other launchers and sustained multiplayer resource pressure also remain open. [Alpha.1 pre-release notes](https://github.com/xiaota888/Horizon-CSL/releases/tag/v0.3.0-alpha.1#user-content-english) · [Full known-issues list](KNOWN_ISSUES.md) · [Worker platform boundaries](docs/java-worker-isolation.md)

## Build and verification

Use Rust **1.99.1**, the supplied `Cargo.lock`, and the pinned Horizon SDK. Run these commands in a workspace with the build prerequisites in place. [Windows and Linux prerequisites](BUILD.md)

```sh
cargo horizon-mod check
cargo test --locked --lib
cargo horizon-mod build
```

Cargo tests cover Rust library logic. The official Launcher **Native Build** validates compilation and linking at the host injection points. Historical Alpha.1 automated results were: Windows Rust 243 passed, 0 failed, 23 ignored; a separate Windows Java 21 fixture run had 23 passed; Ubuntu WSL2 Rust had 245 passed, 0 failed, 24 ignored. Ignored tests are not counted as passes, and these tests were not rerun for this README audit. Existing Windows in-game evidence covers cape frame changes and an HD texture upload; builds passing on both platforms do not mean Linux in-game acceptance passed. [Platform matrix and verification scope](https://github.com/xiaota888/Horizon-CSL/releases/tag/v0.3.0-alpha.1#user-content-english) · [Build outputs](BUILD.md#native-模组和产物)

## Feedback and contact

- **Author and maintainer** [xiaota888](https://github.com/xiaota888)
- **Project home** [xiaota888/Horizon-CSL](https://github.com/xiaota888/Horizon-CSL)
- **Bug and compatibility reports** [GitHub Issues](https://github.com/xiaota888/Horizon-CSL/issues)
- **Email** [522220599@qq.com](mailto:522220599@qq.com)
- **QQ: 522220599**

Please include the CSL version, Horizon build, OS and renderer, provider type, reproduction steps, and log excerpts with account credentials removed. [Contribution guide](CONTRIBUTING.md)

## Licensing and attribution

Horizon CSL is released under **GPL-3.0-only** and preserves the original MCCustomSkinLoader v15.1 copyright and license. Obtain the Horizon SDK separately through official channels. xiaota888 maintains this project independently. [License](LICENSE) · [Attribution](NOTICE) · [Third-party notices](THIRD_PARTY_NOTICES.md)
