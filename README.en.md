<h1 align="center">Horizon CSL</h1>

<p align="center"><strong>A native Rust skin loader for Horizon, based on the core behavior of CustomSkinLoader.</strong></p>

<p align="center">
  <a href="#version-and-status"><img src="https://img.shields.io/badge/Version-0.2.9%20Preview-2f6feb" alt="Version 0.2.9 Preview"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--only-57606a" alt="License GPL-3.0-only"></a>
  <a href="#verified-environments"><img src="https://img.shields.io/badge/Minecraft-26.3-238636" alt="Minecraft 26.3"></a>
  <a href="#verified-environments"><img src="https://img.shields.io/badge/Horizon-f1bb66f-8250df" alt="Horizon f1bb66f"></a>
  <a href="#build-and-tests"><img src="https://img.shields.io/badge/Language-Rust-a23b14" alt="Language Rust"></a>
</p>

<p align="center"><a href="README.md">简体中文</a></p>

[Features](#features) · [Install](#installation-and-downloads) · [Providers](#providers-and-skin-servers) · [Configuration](#configuration-and-local-skins) · [Limitations](#known-limitations) · [Build](#build-and-tests) · [Contributing](#development-and-contributions) · [Contact](#feedback-and-contact)

## Version and status

> [!NOTE]
> **Horizon CSL 0.2.9 Preview** · `READY WITH LIMITATIONS`
>
> Targets Minecraft Java 26.3 and Horizon `f1bb66f` (Native API 0.2). This Preview is available as a local test package while the full port is in development.

Horizon CSL is an independent client mod based on Java CustomSkinLoader v15.1. It loads player skins, capes, separate Elytra textures, and player head textures, and works with verified CSL configurations and skin-server interfaces.

## Features

| Feature | Implementation | Verification |
| --- | --- | --- |
| Player skins and capes | Supported PNG layouts, models, UV texture coordinates, and bounded `.mcmeta` animation frame sheets | This Preview retested skins and static capes in game. Prior evidence covers animation playback and fallback |
| Separate Elytra textures | Elytra loads, caches, and falls back separately from skins and capes | Prior in-game evidence on both platforms with the pinned Horizon build |
| Player heads | Block and item Profile handling, including the legacy Authlib U+0020 single-space name | Prior block evidence. Item acceptance covers the isolated sender with the component 72 fix |
| Profiles and signatures | Profile retrieval and checks for texture properties, signatures, UUIDs, and per-slot sources | Regression tests passed on both platforms. Public Secure Profile player rosters remain unverified |
| Caching and asynchronous work | HTTP caching, trusted Java ProfileCache import, request deduplication, and late-result isolation | Both platforms cover cache continuity, per-slot revocation, session epochs, and texture revisions |
| Resource packs and atlas | Texture overrides, dynamic allocation, and reload | Prior in-game tests cover stacked packs and textures shared by multiple identities. Strict same-frame Vulkan destruction remains unquantified |
| ProviderPlugins and configuration | Schema 1 declarative providers, default sources, custom entries, and ExtraList | Both platforms cover configuration and protocol tests. Public provider availability is tracked separately |

## Verified environments

| Environment | Build verification | In-game check in this Preview |
| --- | --- | --- |
| Windows x64 | SDK, HMOD, and Native passed | Local skin and static cape using RTX 5070 Ti hardware Vulkan |
| Linux x86_64 (WSL) | SDK, HMOD, and Native passed | Local skin and static cape using WSLg llvmpipe software Vulkan |
| Linux hardware Vulkan and native macOS | No acceptance result for these environments | Unverified |
| NCLR and other Horizon-compatible launchers | Only the documented build checks apply | Actual loading and full compatibility remain unverified |

Fabric, Forge, and NeoForge are loaders for Java CustomSkinLoader. This mod requires the Horizon Native environment listed above.

## Installation and downloads

Download Horizon CSL 0.2.9 Preview.1 from the [GitHub Pre-release](https://github.com/xiaota888/Horizon-CSL/releases/tag/v0.2.9-preview.1).

| File | Purpose |
| --- | --- |
| [Horizon-CSL-0.2.9-Preview.hmod](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.2.9-preview.1/Horizon-CSL-0.2.9-Preview.hmod) | Mod package for the Horizon Launcher |
| [Horizon-CSL-0.2.9-Preview-source.zip](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.2.9-preview.1/Horizon-CSL-0.2.9-Preview-source.zip) | Archived source for this build |
| [SHA256SUMS.txt](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.2.9-preview.1/SHA256SUMS.txt) | SHA-256 checksum manifest |
| [RELEASE_NOTES.md](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.2.9-preview.1/RELEASE_NOTES.md) | Release notes |

1. Use the official Horizon Launcher to prepare Minecraft Java 26.3 and pinned Horizon build `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`.
2. Open **Mods** in a test instance and import and enable the `.hmod`. Verify its source, approve native code when the Launcher prompts, and run **Native Build**.
3. Start the instance. The Launcher compiles the native mod for the current platform with the pinned SDK. [Build guide](BUILD.md) · [Preview release notes](PREVIEW_RELEASE_NOTES.md)

## Providers and skin servers

The first-run configuration uses this order. Each texture slot takes the highest-priority result that is available and passes validation.

<details>
<summary>11 default providers in lookup order</summary>

| Order | Source | Protocol |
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

Custom entries can also use `CustomSkinAPIPlus`, `UniSkinAPI`, `WynntilsAPI`, or a registered `provider:<id>`. Follow the server's documentation for its API root, use HTTPS, and serve profile responses and PNGs through the selected protocol. The default ElyBy and CloakPlus plaintext HTTP endpoints each require exact authorization.

Third-party services may return errors or encounter DNS failures. Use the logs to distinguish access-policy denials, provider configuration problems, and protocol parsing errors. [Configuration and schema 1 examples](docs/configuration.md) · [Default JSON](docs/CustomSkinLoader.default.json)

## Configuration and local skins

On the first lookup, the mod creates the UTF-8 file `CustomSkinLoader/CustomSkinLoader.json` under the **instance player directory**. You can start with an existing Java CSL configuration. Extensions, source order, disabled entries, and explicitly empty lists are preserved. If the mod cannot load a valid configuration at runtime, it keeps the last valid one.

| Common field | Default |
| --- | --- |
| `enableTransparentSkin`, `enableCape`, `forceLoadAllTextures` | `true` |
| `threadPoolSize` | `8` |
| `cacheExpiry` | `30` seconds |
| `enableLocalProfileCache` | `false` |

Under `CustomSkinLoader/LocalSkin/`, place PNGs named after the player in `skins/`, `capes/`, or `elytras/`. `LocalSkin` starts eighth and can be moved in `loadlist`. Put one provider object in a `.json` or `.txt` file under `ExtraList/`. A successful config save marks the original file as `.imported`. [Full field reference, reload behavior, and recovery](docs/configuration.md)

## Profile Cache

`ProfileCache/` stores optional disk profiles and is disabled by default. Enable `enableLocalProfileCache` to allow recovery from trusted profiles under the current policy. Java ProfileCache imports validate each slot's source and preserve the original files.

The HTTP cache is under `caches/horizon-csl/`. GET may revalidate cached responses under the current policy. POST does not use the HTTP cache. Offline recovery depends on cached content, purpose, source proof, and current configuration. [Cache cleanup](docs/configuration.md#皮肤站接入与缓存) · [Java v15.1 comparison](docs/compatibility.md)

## Known limitations

> [!WARNING]
> **Player head items still depend on a fix in the official Horizon sender.** The pinned official sender can omit `minecraft:profile` (component 72), leaving head items without their inline texture profile. The isolated patched sender passed in-game acceptance on both platforms. The fix has yet to ship in the official sender, which remains a release blocker.

- **Platforms and public servers.** Linux in-game checks used WSLg software Vulkan. Linux hardware Vulkan, native macOS, real NCLR loading, and other Horizon-compatible launchers have yet to complete acceptance. Public multiplayer Secure Profile rosters also remain unverified.
- **Compatibility and resources.** Java Loader JAR/ZIP and Java SPI compatibility is incomplete. General composition of animated cape frames with resource-pack wing textures and general fallback for textures above 1024 remain incomplete. Strict same-frame GPU resource release has yet to be quantified.
- **Third-party sources.** Public Provider results depend on service availability, DNS, and local access policy.

[Known limitations and reproduction notes](KNOWN_ISSUES.md)

## Build and tests

Use Rust `1.99.1`, the supplied `Cargo.lock`, and the pinned Horizon SDK. Build tooling includes `cargo horizon-mod check` and `cargo horizon-mod build`. See the [build guide](BUILD.md) for dependencies, full commands, and output paths on Windows and Linux.

| Check | Windows | Linux WSL |
| --- | --- | --- |
| Rust tests | 210 passed | 210 passed |
| Build-tool tests | 16 passed | 16 passed |
| SDK check, HMOD build, and Native build | Passed | Passed |
| `cargo fmt --check` | Baseline formatting differences | Baseline formatting differences |
| Clippy | Completed with warnings | Completed with warnings |

Lib and Workspace ran the same 210 Rust cases. All **77** unpacked HMOD files from the two builds matched byte for byte. The original Preview delivery reverified **1,782** historical manifest entries and **114** delivery hashes. Both platforms displayed the test skin and static cape in a local world in this Preview. [Test report](docs/test-report.md)

## Development and contributions

Include reproduction steps and verification results with proposed changes. Describe effects on configuration, default sources, cache authorization, or host interfaces where relevant. [Contribution guide](CONTRIBUTING.md)

## Feedback and contact

- **Feedback email** [522220599@qq.com](mailto:522220599@qq.com)
- **QQ** 522220599

Use these contacts for bug reports, feature suggestions, compatibility issues, skin-server integration, help using the mod, and other project discussions. Include your version, Horizon build, Provider type, reproduction steps, and relevant log excerpts.

## Licensing and attribution

Horizon CSL is licensed under GPL-3.0-only and retains CustomSkinLoader's original copyright and license. Obtain the Horizon SDK separately under its own license. The project is independently maintained and has no official affiliation with the CustomSkinLoader team, Horizon upstream, Mojang, or Microsoft. [License](LICENSE) · [Attribution](NOTICE) · [Third-party notices](THIRD_PARTY_NOTICES.md)
