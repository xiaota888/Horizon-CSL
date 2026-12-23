# Changelog

[简体中文](CHANGELOG.md)

## 1.0.0 · Horizon Nightly c666da0

- Fix empty head properties, HUD faces, frame-local overrides and loader recovery. Separate player and head budgets and prioritize local and visible players.
- Update resource pack, wing and atlas hooks. WSL2 Native Build passed. LAN and in-game rendering need verification.

## 0.3.0-alpha.1

This prerelease builds on 0.2.9 Preview.2 and targets testers using Minecraft Java 26.3 and the pinned Horizon build `f1bb66f` (Native API 0.2). [Build guide](BUILD.md)

### Java providers

- The Native client can run locally approved CSL v15.1 SPI JARs and ZIPs in separate Java 21 workers. Manual approvals pin archive and runtime library digests, with dependency locking in schema 2. Workers handle profile lookups and restricted resource reads, with diagnostics for startup, callbacks, revocation, and recovery. [Worker guide](docs/java-worker.md) · [Dependency locks](docs/java-provider-lock.md)
- At startup, the client discovers approved schema 1 archives at the top level of `CustomSkinLoader/Plugins/`, with one SPI per archive. New configurations merge default sources by priority. Existing configurations match sources in place and preserve order, explicit fields, and disabled entries. Diagnostics distinguish missing archives, revoked approvals, and unknown types. [Instance setup and discovery rules](docs/java-worker.md)
- Installation, re-enabling, and changes to versions, dependencies, and source options apply after a restart. Editing ordinary Loader options now preserves the active binding for an unambiguously matched, approved, auto-discovered source until restart. Removal, disabling, revocation, and stricter isolation can still revoke the active lease while the client runs. [Restart policy](docs/java-worker.md) · [Version locks](docs/java-provider-lock.md)
- Platform supervision manages worker process trees, staging directories, and shutdown cleanup. Windows basic mode uses Job Objects and resource limits. Restricted mode refuses to start on Windows. Linux restricted mode requires Landlock ABI 3 or later and working seccomp. Current runtime evidence comes from WSL. [Isolation limits](docs/java-worker-isolation.md)

### Textures and capes

- Capes now accept a single horizontal strip with explicit frame dimensions alongside supported vertical strips. An out-of-range default frame time triggers static fallback even when every selected frame supplies its own timing. When a valid animation exceeds the residency budget, the client renders the first physical frame, uses its pixels to detect the wing area, and can retry on a later refresh. [Compatibility guide](docs/compatibility.md)
- After UV processing, valid static HD skins with a long edge above 2048 pixels are scaled proportionally to 2048. Available textures remain usable when the CPU budget or atlas slots fill, and HD can resume when space becomes available. The client preserves RGBA data in skin and 64-pixel fallback textures, protects slots referenced by the previous frame, and rejects stale atlas generations after a resource-pack reload. Player and item-head HD textures use their corresponding atlas recovery paths. [Compatibility guide](docs/compatibility.md)

### Configuration and ProfileCache

- Added in-game Mods → Horizon CSL → Config choices for capes and skin transparency. Both default to the JSON setting. The mod details show a short bilingual description and QQ with native Homepage and Issues buttons. [Configuration guide](docs/configuration.md)

- The main configuration and ExtraList accept string, Boolean, and numeric `userAgent` values, matching Java CSL v15.1 scalar parsing. [Configuration guide](docs/configuration.md)
- The new opt-in `horizonWriteJavaLocalProfileCache` setting requires `enableLocalProfileCache` and respects `forceDisableCache`. It writes verified local Legacy textures only when every written slot still matches its configured source. Existing records stay intact, and concurrent first writes publish a single complete file. [Configuration guide](docs/configuration.md)
- Java ProfileCache accepts a top-level `null`, including UTF-8 BOM input. A corrupt preferred record can fall back to a supported legacy record for the same UUID and player name. If an explicitly mapped filename contains both a UUID and name, both must match the target identity. Source checks still apply per texture slot. [Compatibility guide](docs/compatibility.md)

### Builds and current limitations

- Removed the test feature from the production Cargo manifest because the pinned launcher rejected it. Java 21 fixtures remain available through an explicit Rust libtest run. [Build guide](BUILD.md) · [Fixture commands](docs/java-worker.md)
- The pinned Horizon LAN sender can omit the `minecraft:profile` component (72) for player-head items. A test with an isolated patched sender passed. A compatible official Horizon release with the fix is still pending. [Known limitations](README.en.md#known-limitations)
- Real launcher testing covered the positive online signed Skin/Cape path and a custom standalone local elytra texture. Live Secure Profile rejection cases, signed texture attribution for Tab faces, an official signed standalone Elytra sample, production third-party SPI archives, and historical remote production ProfileCache remain open. [Known issues](KNOWN_ISSUES.md)
- Vulkan traces paired objects and bound memory with their release events. The cause of Windows WDDM process dedicated-memory growth remains open. NCLR Native/WASM, other launcher support, and production Java worker hot migration remain pending. [Known issues](KNOWN_ISSUES.md)

### Unreleased development changes

The five commits after Preview.2 cover the development baseline, Java Worker integration, dependency locks and process supervision, filesystem and migration lifecycle hardening, and Linux containment and migration publication. Candidate preflight, approval and liveness rechecks, rollback, and revocation-aware generation publication have implementation and controlled-test evidence. The alpha production entry applies changes after restart. [Worker isolation](docs/java-worker-isolation.md)

| Change type | Sections in this release |
| --- | --- |
| Added, Changed, Security & Permissions | Java providers, Configuration and ProfileCache |
| Fixed, Performance & Reliability | Textures and capes, Java providers |
| Compatibility, Build & Tooling, Deferred / Blocked | Builds and current limitations |


## 0.2.9 Preview.2

Added an independent Java Worker fixture, declarative migrations, local Java ProfileCache export, UTF-8 BOM support for configuration, and fixes for static cape sizes and wing composition. [Full release notes](PREVIEW_RELEASE_NOTES.md)

## 0.2.9 Preview.1

- Made the Chinese README the primary guide and synchronized the English version. The contribution and release guides use the same feedback channels. [Chinese README](README.md) · [English README](README.en.md) · [Feedback and contact](CONTRIBUTING.md#反馈与联系--feedback-and-contact)
- Switched the HD texture budget to the pinned Rust toolchain's `AtomicUsize::try_update`, preserving compare-and-update order, accounting, and release behavior.

### Inherited from the verified 0.2.9 baseline

Earlier work covered HTTP cache upgrade continuity, gzip, static cape and animation detection, single-space Authlib heads, and 96×48 and 160×80 static capes. [Known issues](KNOWN_ISSUES.md) · [Test report](docs/test-report.md)

## 0.2.8 FINAL FROZEN

Historical delivery covering source verification, URL identity, legacy cache refresh, descriptor revocation, and cape fallback.
