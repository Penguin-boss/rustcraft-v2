# HANDOFF - Rustcraft (fork of Polyfrost/OneLauncher)

> STATUS: All four Rustcraft steps are done, plus the PolyPlus removal (see 3c).
> NEXT ACTION: none. CI (`.github/workflows/windows-x64.yml`) is the first real compile; push when ready.
> The tree cannot be compiled locally (no MSVC linker); GitHub Actions is the first real type-check.

## 0. Repo facts (read these first)

- Real project root: `C:\Users\sankeerth\Downloads\OneLauncher-main\OneLauncher-main` (the clone is nested one level below the session cwd).
  All paths in this doc are relative to that project root unless stated.
- There was NO `.git` anywhere when this session started. `git init` was run at the project root and the baseline + this file were committed as the Step 0 commit.
  The working tree is otherwise a pristine `Polyfrost/OneLauncher` import (all original files, no source edits).
- Rust workspace, `members = ["packages/*"]`, edition 2024, rust-version 1.97, version 2.13.1.
- Default build target here is Windows x64 (`oneclient_app` is a Freya desktop UI, not Tauri, despite the old packager NSIS text).
- We CANNOT compile locally (no MSVC linker). `cargo` 1.99.1 and network DO work; `cargo metadata` / `cargo generate-lockfile` are usable to update `Cargo.lock`. Do not assume a successful `cargo check`.
- Remote: `https://github.com/Penguin-boss/rustcraft-v2.git`. All five steps are pushed there on `main`.
- CI is a single workflow, `.github/workflows/windows-x64.yml`: it builds `oneclient_app.exe` for `x86_64-pc-windows-msvc` with `cargo build --release --locked` and uploads it as the `MyLauncher-windows-x64` artifact (copied to `MyLauncher.exe`). Every upstream release/publish workflow was removed. CI is green: run `46341356748` on `2993f09` built the 25.6 MB `MyLauncher-windows-x64` artifact (Actions -> Windows x64 -> Artifacts).
- The local cargo registry cache already contains `keyring-3.6.3` (and `windows-0.62.2`).

## 1. Goal

Turn OneLauncher into **MyLauncher** with:

1. No Microsoft login. Remove Microsoft/Xbox/Minecraft-services auth, Sentry and Discord RPC. Ely.by is the ONLY account type; no offline accounts. Remove the offline-account gating that required a Microsoft account.
2. Ely.by login via the Yggdrasil API at `https://authserver.ely.by/auth`: authenticate, refresh, validate, invalidate, signout. 2FA via `password:token` with a UI hint. Tokens in the OS keychain, never in files or logs. `authlib-injector.jar` downloaded once, cached, and passed as `-javaagent:<path>/authlib-injector.jar=https://authserver.ely.by/api/authlib-injector`. Show the Ely.by head/skin in the account UI, refresh tokens silently at launch, and if refresh fails because the network is down still let the user launch. Account switcher: "Add Ely.by account" and "Remove account".
3. Low-end PC tuning (4 GB RAM): "Low performance mode" setting ON by default (no animations/blur/shadows); max heap = min(2 GB, 50% of RAM); `-Xms` about 512 MB; download concurrency 4; SerialGC if heap < 2 GB else G1GC (decided at launch, never ZGC, skip if user args already set a GC); release profile opt-level "s", lto "thin", codegen-units 1, panic "abort", strip true.
4. Rename to MyLauncher (app name, identifier `org.mylauncher.MyLauncher`, window title, installer name). Keep GPL-3.0 and credit Polyfrost/OneLauncher in the README.
5. A unit test for parsing an Ely.by authenticate response.

## 2. Rules (do not break these)

- Make small, targeted edits. Never restore or overwrite whole files or crates from the original repo.
- Never run `git pull`, merge or rebase. No merge conflict markers anywhere.
- No database changes: no new columns, no migrations, no new fields on DB row structs. New settings go in the launcher settings file (`LauncherSettings`).
- When you add or change a field, enum variant or function, search the WHOLE workspace and update every use site in the same step.
- After editing a file, re-read it: braces match, no value used after being moved (use `.clone()`), no leftover callers of deleted code.
- Work order: Microsoft removal -> Ely.by -> low-end tuning -> branding -> final leftover search.
- Commit after each step with `git add -A` and `git commit`, then STOP and wait for the user to say "continue".
- Keep this HANDOFF.md updated after every step and commit it with the code.

## 3. What is done

- Step 0: read the repo, mapped all Microsoft/Sentry/Discord touchpoints, wrote this file, `git init` + baseline commit.
- Step 5 (final search): removed the last `Microsoft`/`Xbox` account wording from the bundled crash remedies (`oneclient_core/assets/crashes.json` is valid JSON). Final greps show zero `AccountKind`, `is_microsoft`, offline-account, Sentry, Discord-RPC, MSA or Xbox-auth references. The only `Microsoft` references left are the Microsoft OpenJDK vendor (`oneclient_java/src/vendors/microsoft.rs`, `microsoft_java.rs`, Java settings), vanilla-launcher account filenames that migration deliberately skips, and the `com/microsoft/aad/` mod blacklist. No merge markers; `Cargo.lock` has no removed crates and does contain `keyring`; `cargo metadata` exits 0 and every edited file parses with rustfmt. Tokens are `#[serde(skip)]`, the account Debug impl redacts them, and a unit test asserts they are absent from the serialized record.
- Step 4 (branding): packager `product-name = "MyLauncher"` and `identifier = "org.mylauncher.MyLauncher"`, new long description; `build.rs` ProductName/FileDescription; `WINDOW_TITLE = "MyLauncher"`, `WINDOW_APP_ID = "org.mylauncher.MyLauncher"`, `LAUNCHER_LABEL = "MyLauncher v..."`; Windows named-pipe endpoints, shortcut fallback stem, macOS shortcut bundle id, desktop entry names, cluster/type/filter display labels, theme preview and feedback copy renamed. All 81 user-facing `OneClient` values in `lang/en_us.json` became `MyLauncher`; 6 crate descriptions updated. Linux desktop template renamed to `org.mylauncher.MyLauncher.template` and referenced from the packager; flatpak manifest/metainfo renamed to `org.mylauncher.MyLauncher.*` with new id/name/description. README rebranded with an explicit GPL-3.0-only licence + Polyfrost/OneLauncher credit section. Internal identifiers kept on purpose: crate/binary name `oneclient_app`, `ClusterKind::OneClient`, legacy data-dir names, upstream updater endpoint, `OneClient.icon` asset catalog, and the AUR/COPR/Nix upstream artifact names.
- Step 3 (low-end tuning): `LauncherSettings.low_performance_mode` (default true) with a toggle in Settings > Appearance and i18n. `oneclient_common/src/memory.rs` gained `low_end_mem_max()` = `(total/2).clamp(512, 2048)`; `game/launch.rs` clamps the resolved heap to it in low mode and reuses that value for the session record. `oneclient_mc/src/arguments.rs::performance_flags` no longer considers ZGC: custom GC wins, otherwise SerialGC below 2 GB (or Java < 8) and G1 at/above 2 GB, `-Xms` = min(512, heap); tests updated. `NetConfig.max_inflight_requests` (default 64) replaces the hardcoded semaphore; `set_config` swaps it, low mode sets 4 via `settings::LOW_PERFORMANCE_CONCURRENCY`. New `oneclient_app/src/effects.rs` global switch + `LowPerformanceExt` routes all 32 `shadow`/`backdrop_blur` call sites (19 files) through `low_perf_*`; animation clock and `use_animations_enabled` also respect low mode. Release profile is `opt-level = "s"`, `lto = "thin"`, codegen-units 1, panic abort, strip.
- Step 2 (Ely.by): added `keyring = "=3.6.3"` with the `windows-native` feature and refreshed `Cargo.lock`. New `oneclient_auth/src/ely.rs` implements authenticate/refresh/validate/invalidate/signout against `https://authserver.ely.by/auth`, maps 2FA (`password:code`) and invalid-credential errors, and exposes `parse_authenticate_response` with unit tests (task item 5) plus `skin_url`. New `keychain.rs` stores an access/refresh/client-token JSON blob in the Windows Credential Manager (service `org.mylauncher.MyLauncher`). `MinecraftAccount` now has `client_token`, all three token fields are `#[serde(skip)]` so `auth.json` cannot contain them, and its Debug impl redacts them. `AuthService` now has `add_ely_account`, silent validate/refresh at launch, network-down fallback that still launches, `RefreshRejected` -> signed out, keychain cleanup + remote invalidate on remove, and `sign_out`. New `oneclient_core/src/game/authlib.rs` downloads `authlib-injector-1.2.8.jar` once into `paths::authlib_injector_file()` and launch pushes `-javaagent:<path>=https://authserver.ely.by/api/authlib-injector`; `${user_type}` is now `mojang`. New `components/ely_login.rs` dialog (masked password, 2FA hint) wired into the account switcher ("Add Ely.by account" + per-row "Remove account"), Settings > Accounts and onboarding, with an app-side `AddElyAccountMutation`. `use_player_skin` now reads `https://skinsystem.ely.by/skin/<uuid>.png`. i18n keys added. `cargo metadata` and rustfmt parse checks pass.
- Step 1 (Microsoft/Sentry/Discord removal): deleted `oneclient_auth/src/{msa,diagnostics,offline}.rs`, `tests/offline.rs`, `core/examples/auth_msa.rs`, `core/src/reporting.rs`, `app/src/components/microsoft_login.rs` and the whole `packages/oneclient_discord` crate. Removed `AccountKind`/`MicrosoftLoginSession`/`BrowserLogin`/`DeviceCodeLogin`, MSA errors + Xbox guidance + offline helpers, the MSA login state machine, the offline gate and debug corrupt-token aid. Removed Sentry (deps, init, tracing layer, setting + UI + i18n, consent gate, `SentryExclusion` -> `ExpectedError`) and Discord RPC (deps, `LauncherState.discord`, presence calls, setting + UI + i18n, logger target). Rewrote `hooks/queries/auth.rs` (queries + remove/set-default/refresh only), `view/app/settings/accounts.rs` (list/remove/refresh/default, no add yet), `view/onboarding/account.rs` (button routes to Settings > Accounts until Step 2). Updated lobby/navbar/wardrobe/chat/polyplus/sync/sharing filters, debug page, i18n, `arguments.rs` clientId, examples. `cargo metadata` succeeds and `Cargo.lock` no longer contains sentry/discord.

## 3b. Rustcraft rebrand (current work)

### Step 1 - rename to Rustcraft (DONE, commit "feat: rebrand to Rustcraft ...")
- **Identifier**: `org.rustcraft.Rustcraft` in the packager (`product-name = "Rustcraft"`, publisher/copyright now Rustcraft), `WINDOW_APP_ID`, keychain service, Windows named pipes (`\\.\pipe\org.rustcraft.Rustcraft[-dev].ipc`), macOS shortcut bundle id, flatpak id/launchable and the linux desktop template file name.
- **KEYCHAIN**: the service name changed from `org.mylauncher.MyLauncher` to `org.rustcraft.Rustcraft`, so **every existing logged-in account is now signed out and must sign in to Ely.by again**.
- **User-visible strings**: all 81 `MyLauncher` values in `lang/en_us.json` became `Rustcraft`; window title, `LAUNCHER_LABEL`, tray/notification/error/toast text, splash wordmark, cluster type/filter labels, theme preview, feedback copy, installer message, NSIS section names, crash-remedy text, README, flatpak metainfo, desktop entries, and the launcher name passed to Minecraft (`${launcher_name}`) and the game-log header.
- **Updater**: disabled. `updater.rs` is now documented no-op stubs (`spawn_update_check`, `spawn_simulated_update`, `simulate_manual_update_toast`); nothing checks for, downloads, prompts about or installs updates, including from the debug page. `UPDATE_CHOICE_INSTALL` is kept only so the prompt overlays compile.
- **Social UI hidden**: `chat::SOCIAL_FEATURES_ENABLED = false` short-circuits `use_chat_allowed()`, which hides chat/party/friends/lobby and forces `social_allowed` off. Reason: Poly+ runs on Polyfrost's backend and joins through `sessionserver.mojang.com`, which cannot work with Ely.by-only accounts.
- **Icons**: new Rustcraft mark (black rounded square, rust hexagon ring, ember diamond, amber highlight) generated at 512/256/128/64/32/50 px plus a multi-size `icon.ico` and `icon.icns`; `assets/logo.svg`, `assets/icons/icon-logo.svg` and the Xcode composer mark replaced with the same shape in `currentColor`. `theme::wordmark` now composes the mark with the font-rendered word "RUSTCRAFT"; the splash uses it.
- **CI**: `.github/workflows/windows-x64.yml` still builds `oneclient_app`, uploads `dist/Rustcraft.exe` as artifact `Rustcraft-windows-x64`.
- **Workspace metadata**: `homepage`/`repository`/`documentation` point at `https://github.com/Penguin-boss/rustcraft-v2`; `authors` keep the Polyfrost attribution (GPL-3.0).

### Step 2 - black + rust palette (DONE)
- **Themes**: all four built-in JSON themes rewritten. Dark = `page #0A0A0B`, `page_elevated #121214`, `card #1A1A1D`, `component #1C1410` (rust-tinted panel), `border #2B221D`, `text #F2E8E1`, `text_secondary #A89A90`, `accent #B7471C`. Light is warm off-white (`#F6F0EA`/`#FFFCF9`) with the same copper accent. Names are now "Rust Dark"/"Rust Light"; theme ids are unchanged. No old blue/purple (`#2B4BFF`, `#7A64FF`, `#415EFF`...) remains anywhere.
- **Palette API** (`theme/colors.rs`): added `RUST/COPPER/RUST_LIGHT/RUST_HIGHLIGHT/EMBER/AMBER/HOT_COPPER` consts plus `ember()`, `amber()`, `warning()`; `brand_hover()` now lifts copper to ember; `danger #F2543D`, `success #5FB760`; warm `ON_LIGHT_BG`/`ON_DARK_BG`; warm syntax `code_*` colours; `toast_action` muted.
- **Primary button contrast**: `#F2E8E1` on `#B7471C` is 4.43:1 (just under AA) and `#0A0A0B` is 3.70:1, so the copper fill keeps pure **white** text (5.34:1) and the ember hover switches to near-black (6.95:1). Implemented with `colors::on_accent(background)` inside `Button`.
- **Glow** (`effects.rs`): `ember_glow()` (ember 32% alpha, 16px blur) and `amber_glow()` (12px). Applied through `low_perf_shadow` so low-performance mode still turns them off: primary buttons, active navbar item, selected instance row, tab underline (flat ember), progress fill. Focused inputs get a flat 1px ember border.
- **Ember accents**: buttons (all variants) focus border, toggle focus + on-state border, tab underline, navbar active border, selected version card / recents card / package selection / segmented control / filter menu / cluster picker borders.
- **Radius**: `theme::rounded_px` clamps authored 6-20px corners into the 8-10px band; pills (>=100) and the pixel themes (`radius_scale = 0`) are untouched.
- **Art**: the seven onboarding SVGs recoloured from blue/purple to the rust/ember family; chart slice colours, status-bar amber, dark scrims and gradients warmed to match.

### Step 3 - credit (DONE)
- Settings > Launcher now ends with an **About** section (`view/app/settings/launcher.rs`, `AboutRustcraft`): "Rustcraft - inspired by OneClient by Polyfrost. Licensed under GPL-3.0.", the build version, and buttons linking to `https://github.com/Polyfrost/OneLauncher` and the Rustcraft source repo. Strings live under `oneclient.settings.about.*`.
- README keeps the GPL-3.0-only section, the Polyfrost credit line and the source-repository link.

### Step 4 - final search (DONE)
Greps run over the whole workspace for `OneClient`, `OneLauncher`, `One Launcher`, `MyLauncher`, `Polyfrost`, `org.polyfrost`, `org.mylauncher`, the old palette hexes and merge markers.
- **Merge markers**: 0. **Old palette values** (`#2B4BFF`, `#7A64FF`, `#415EFF`, `#A191FF`, `#747DFF`, `#516CFF`, `#11171C`, `#D5DBFF`, `#151C22`, `#1A2229`, `#757883`, `#D0D7F3`): 0.
- **Translation keys**: 0 missing (a script compared every `"oneclient.*"` literal in Rust against `lang/en_us.json`); removed 12 dead keys (the 9 `oneclient.updater.*` strings for the disabled updater and 4 obsolete Microsoft sign-in strings). 3 unreferenced keys remain on purpose (`common.yes`, `common.no`, `wardrobe.error.no_variant`).
- **`MyLauncher` / `org.mylauncher`: 0 outside this file.** The counts below exclude HANDOFF.md itself, which keeps the history of the previous rename.

Remaining occurrences and why they were kept (counts exclude HANDOFF.md):

| Pattern | Count | Files | Reason |
|---|---|---|---|
| `OneClient` | 190 | 63 | Internal identifiers and data paths (see breakdown below) |
| `OneLauncher` | 31 | 16 | Attribution, upstream URLs, release tooling |
| `Polyfrost` | 56 | 25 | Attribution, consent/status plumbing, upstream URLs |
| `org.polyfrost` | 8 | 2 | AUR package id + a Java package matcher in `crashes.json` |
| `MyLauncher` / `org.mylauncher` | 0 | 0 | Fully replaced |

`OneClient` breakdown: **internal identifiers** (`ClusterKind::OneClient`, `TypeChoice::OneClient`, `ExportMode::OneClient`, `Filter::OneClient`, `OneClientApp`, `ONECLIENT_STEPS`, `OneClientVersion`, `ONECLIENT_*` env vars) ~91 across app/db/cluster; **data directory and migration** (`paths::APPLICATION = "OneClient"`, `settings::data_dir::FOLDER_NAME`, `MigrationSource::OneClientV1`, `join("OneClient")`, `launchers/oneclient_v1.rs` fixtures) ~59; **test fixtures** that mimic real Polyfrost bundle names (`"OneClient 1.21.11 Fabric [...]"`) and test paths (~26); plus a handful of doc comments.

Specific kept files and reasons:
- `README.md`, `ATTRIBUTION.md`, `LICENSE`, `Cargo.toml` `authors`: Polyfrost attribution required by GPL-3.0 (and by the credit step).
- `CONTRIBUTING.md`, `CHANGELOG.md`: repository documentation/history, not shipped in the app.
- `packages/oneclient_app/lang/en_us.json`: the About credit ("Rustcraft - inspired by OneClient by Polyfrost...") and the onboarding copyright line ("Design © 2026 Polyfrost. All rights reserved.") - an existing copyright notice that must not be removed.
- `packages/oneclient_app/src/constants.rs`: `UPDATER_ENDPOINT`/`RELEASES_URL` (GitHub Polyfrost URLs) - dead now that the updater is disabled, kept for reference.
- `packages/oneclient_app/src/view/app/settings/launcher.rs`, `distribution/flatpak/*.metainfo.xml`: credit links to the upstream project.
- `packages/oneclient_app/src/platform.rs`, `core/src/changelog.rs`, `common/src/constants.rs` (`DISCORD_URL`), `net/src/status.rs`: upstream support/status/changelog URLs kept on purpose.
- `packages/oneclient_common/src/paths.rs` (`ORGANIZATION = "Polyfrost"`): the on-disk data directory; renaming would orphan every install.
- `packages/oneclient_core/src/sync/http.rs`, `sharing/http.rs`, `settings/exts`: `store.name() == "polyfrost"` is persisted in the sync/share ledger.
- `packages/oneclient_core/assets/crashes.json`: matches the real Java package `org.polyfrost.vanillahud` in user crash logs; also the `account.xbox.com` remedies were replaced in the earlier step.
- `packages/oneclient_app/src/components/status_bar.rs`, `view/app/debug.rs`: the `polyfrost_up` service probe (URL-driven) and its debug simulator; `chat.rs` has one doc comment naming Polyfrost's backend.
- `distribution/aur/*`, `distribution/copr/*`, `nix/package.nix`, `flake.nix`, `knope.toml`: upstream packaging/release tooling that points at the old artifacts; not used by the Windows workflow.
- `packages/oneclient_app/distribution/Info.plist`: `CFBundleIconName` still names the macOS asset catalog `OneClient.icon` (unused on Windows).
- `packages/oneclient_app/Cargo.toml`: the NSIS migration still deletes the old `OneClient.exe` binary on upgrade.
- `Cargo.lock`: contains the `polyfrost.org` homepage copied into a crate's metadata.

### Polyfrost URLs kept on purpose (not changed)
- Updater/RELEASES: `github.com/Polyfrost/OneLauncher/releases/latest` (+ `latest.json`, pubkey) - dead code now that the updater is disabled, kept for reference.
- Changelog: `github.com/Polyfrost/OneLauncher/releases/latest/download/changelog.json` (`oneclient_core/src/changelog.rs`).
- Crash data: `raw.githubusercontent.com/Polyfrost/CrashData/.../crashes.json`.
- Support: `discord.gg/polyfrost`, `github.com/Polyfrost/OneLauncher/issues/new/choose` (`platform.rs`), `discord.com/invite/polyfrost`.
- Services: `status.polyfrost.org/index.json`, `plus.polyfrost.org`, `data-v2.polyfrost.org`, `meta.polyfrost.org`, `polyfrost.org/legal/{terms,privacy}`, `polyfrost.org` consent gate.

### Other strings kept on purpose
- Data directory: `oneclient_common::paths` `ORGANIZATION = "Polyfrost"`, `APPLICATION = "OneClient"` and `settings/data_dir.rs` `FOLDER_NAME = "OneClient"` (renaming would orphan every existing install).
- `ClusterKind::OneClient`, `TypeChoice::OneClient`, `ExportMode::OneClient`, `Filter::OneClient`, `OneClientApp`, `ONECLIENT_*` env vars, `MigrationSource::OneClientV1` and its "OneClient" label (names the launcher being migrated from).
- Test fixtures that mimic real bundle names (`"OneClient 1.21.11 Fabric [...]"`) and test paths (`D:\OneClient`, `/home/alex/.local/share/OneClient`).
- Copyright/attribution: `LICENSE`, `ATTRIBUTION.md`, `onboarding.copyright` ("Design © 2026 Polyfrost") and the README credit line.
- `store.name() == "polyfrost"` in sync/sharing: persisted in the share/sync ledger, renaming would break existing records.
- `crashes.json` matches `at org.polyfrost.vanillahud...` (a real Java package in user crash logs).

## 3c. PolyPlus removed from bundled content (DONE)

### Investigation (what was checked)
- Bundles are **not** hardcoded in the launcher. `BundlesManager` fetches `{meta_url_base}/oneclient/bundles/{channel}/metadata.json` (`https://data-v2.polyfrost.org/oneclient/bundles/stable/metadata.json`), which lists the `.mrpack` archives per Minecraft version and loader; each archive carries a `modrinth.index.json` with `Managed { provider: Modrinth, project_id, version_id, sha1 }` files. Installed packages are materialised from that index.
- The real `metadata.json` has bundles for `1.8.9 (ornithe)`, `1.21.1`, `1.21.10`, `1.21.11`, `26.1.2`, `26.2`, `26.3` (fabric), four or five bundles each: hud, performance, qol, utility (+ skyblock on 26.x).
- **PolyPlus is `mods/polyplus-2.4.1+<mc>.jar`, Modrinth project `Iw9mZi4a`**, and it is present in *every* bundle of *every* version/loader checked (1.8.9, 1.21.11, 26.3). It is the mod that draws the in-game OneClient title screen, the blue Play button and the Polyfrost footer.
- **Polydium is a separate package**, not inside PolyPlus: `polydium-1.4.25+1.21.11.jar` (project `hbSfT032`) in the 1.21.11 performance bundle and `Polydium-1.4.23.jar` in the 1.8.9 one. Sodium, Lithium, FerriteCore, ModernFix, ImmediatelyFast, EntityCulling, Iris and the rest are all separate entries in the performance bundle.
- **Nothing else requires PolyPlus.** All 164 distinct Modrinth projects shipped by the bundles fetched (1.8.9, 1.21.11, 26.3; hud/performance/qol/utility) were queried through the Modrinth v2 API: **0** declare `Iw9mZi4a` as a required dependency, and the bundles' `fabric_loader_dependencies.json` overrides never mention it.
- PolyPlus itself requires only Fabric Language Kotlin (`Ha28R6CL`) and OneConfig (`AibBIVmj`). Both are shipped by every bundle for other mods, so **nothing exists only to support PolyPlus** and no second package needed excluding.
- Consequence: the in-game title screen falls back to vanilla Minecraft; no alternative perf mod was needed because Polydium is untouched.

### Implementation
- `oneclient_content/src/bundles/install.rs`
  - `EXCLUDED_PROJECT_IDS = ["Iw9mZi4a"]`, `is_excluded_package()` (id or any id spelling "polyplus") and `is_excluded_file()` (also matches an external file's id/name/url/meta name, so a bundle that ships it outside Modrinth is caught).
  - `wants_file()` returns false for excluded files. That single choke point covers install, `wanted_bundle_files`, `enabled_bundle_projects` and `enabled_bundle_bytes`, so PolyPlus is never installed, never counted and never reported as wanted.
  - `heal_restores()` refuses to re-enable an excluded package, so the "heal switched-off bundle content" repair cannot undo the removal.
  - New `disable_excluded_bundle_content()` runs at the end of `install_cluster_bundles` (called at launch, on create, on reset and on share import): it walks the tracked artifacts and calls `PackageStore::set_artifact_enabled_to(hash, false)` for any enabled copy whose package id or sha1 matches an excluded bundle file. Only the mod file is disabled - worlds, saves, configs, caches and every other mod are untouched, and nothing is deleted.
- `oneclient_app/src/essential.rs`: Poly+ removed from `ESSENTIAL_PACKAGES` (now empty), so a leftover copy can be disabled or removed by the user instead of being locked. `POLYPLUS` metadata stays because the invite flow uses it to recognise the mod; the unit test now asserts nothing is protected.
- `oneclient_app/src/hooks/chat.rs`: joining a world invite no longer runs `add_polyplus` while `SOCIAL_FEATURES_ENABLED` is false, so the invite path cannot reinstall it. The join itself still proceeds.

### What an instance now contains (minus `mods/polyplus-*.`)
| Version | HUD | Performance | QoL | Utility |
|---|---|---|---|---|
| 1.21.11 fabric | 15 mods | 46 mods | 74 mods + 3 shaderpacks | 38 mods |
| 1.8.9 ornithe | 7 mods | 18 mods | - | - |
| 26.3 fabric | 16 mods | 45 mods | - | - |

Every other mod in those bundles is kept; the only file dropped from each bundle is `mods/polyplus-<version>+<mc>.jar`.

**CI validated it**: run `46584301477` on `8b77a86` built and uploaded `Rustcraft-windows-x64` (25.5 MB). Two compile errors the local toolchain could not catch were fixed in `8b77a86`: the `#[tracing::instrument]` attribute that belonged to `install_cluster_bundles` had been left above the new function, and `PackageStore::set_artifact_enabled_to` returns `(bool, LiveSync)`, so the matches use `Ok(_)`.

## 4. What is in progress / follow-ups

- Nothing is half-edited. The Rustcraft Step 1 rename is committed and the tree resolves with `cargo metadata`.
- CI has been validated end to end: run `46341356748` built and uploaded the artifact. The only workflow now builds the raw Windows x64 executable; there is no installer, signing or release automation. The AUR/COPR/Nix files still reference upstream `OneClient_...` artifacts if those channels are revived later.
- Poly+ session join still targets `sessionserver.mojang.com`, and wardrobe skin/cape upload still targets `api.minecraftservices.com`; with Ely.by tokens those social/cosmetic actions need Ely.by-side equivalents.
- Non-Windows keychain is the keyring crate's in-memory mock; add `linux-native-sync-persistent`/`apple-native` if Linux/macOS token persistence is required.

## 5. Key architecture

- `packages/oneclient_auth` owns accounts. `AuthService` (`src/service.rs`) wraps `CredentialsStore` (`src/store.rs`), which persists metadata to `auth.json`; tokens live in the OS keychain (`src/keychain.rs`). Ely.by protocol is `src/ely.rs`; the account model is `src/data.rs`.
- `LauncherState` (`oneclient_core/src/state.rs`) holds `auth: Arc<AuthService>`. `oneclient_core/src/dev.rs` builds the same struct literal and must be updated whenever fields change.
- UI: Freya (Rust) components under `oneclient_app/src`. Auth queries/mutations in `hooks/queries/auth.rs`; account UI in `components/account_switcher.rs`, `components/ely_login.rs`, `view/app/settings/accounts.rs`, `view/onboarding/account.rs`.
- Ely.by launch integration: cache + `-javaagent` in `oneclient_core/src/game/authlib.rs` (download URL pinned to authlib-injector v1.2.8), wired in `game/launch.rs`; `${user_type}` is `mojang` in `oneclient_mc/src/arguments.rs`.
- Launch: `oneclient_core/src/game/launch.rs` -> `oneclient_mc/src/arguments.rs::java_arguments()`. JVM tuning is `performance_flags()` in the latter. Account access token is substituted into `${accessToken}` / `${auth_access_token}` / `${auth_session}`.
- Settings: `LauncherSettings` in `oneclient_core/src/settings/launcher.rs` (serde JSON, `#[serde(default)]`). `settings/store.rs` loads/saves with per-field salvage; `settings/mod.rs::net_config()` pushes settings into `NetConfig`.
- HTTP: `NetConfig.max_inflight_requests` (default 64) drives the semaphore in `oneclient_net/src/service.rs`; `settings/mod.rs::net_config` sets it to 4 in low-performance mode and `LauncherSettings::max_concurrent_requests` otherwise.
- Low-performance mode: `LauncherSettings.low_performance_mode` (default true) drives `effects::set_low_performance` (shadows/blur), the animation clock, the heap clamp in `game/launch.rs` and the network limit.
- Branding: `MyLauncher` everywhere user-visible; internal crate/binary and legacy path names still `oneclient_*`. Metadata lives in `packages/oneclient_app/Cargo.toml` `[package.metadata.packager]` (`product-name`, `identifier`, `long-description`, formats) and the NSIS preinstall section; `packages/oneclient_app/build.rs` (Windows version resource); `packages/oneclient_app/src/constants.rs` (`WINDOW_TITLE`, `WINDOW_APP_ID`, updater URLs); `oneclient_common/src/constants.rs` (`LAUNCHER_LABEL`); `distribution/` (flatpak, aur, copr, nix, linux desktop template).

## 6. Microsoft-auth touchpoint inventory (completed in Step 1; kept as a map)

### 6a. Delete outright
- `packages/oneclient_auth/src/msa.rs` (851 lines, all Microsoft/Xbox/Minecraft endpoints).
- `packages/oneclient_auth/src/diagnostics.rs` (349 lines, Xbox error guidance + samples).
- `packages/oneclient_auth/src/offline.rs` (offline account / offline UUID / username validation).
- `packages/oneclient_auth/tests/offline.rs` (replace with the Ely.by parse test).
- `packages/oneclient_core/examples/auth_msa.rs`.
- `packages/oneclient_app/src/components/microsoft_login.rs` (DELETE the file; MS-JDK `microsoft_java.rs`/`microsoft_java_prompt.rs` are UNRELATED - keep them).
- `packages/oneclient_discord/` (whole crate: RPC only). Discord invite links/icons stay.
- `packages/oneclient_core/src/reporting.rs` (Sentry).

### 6b. Auth crate edits
- `packages/oneclient_auth/src/lib.rs`: module decls + re-exports (`AccountKind`, `BrowserLogin`, `DeviceCodeLogin`, `MicrosoftLoginSession`, `offline_*`, `AuthErrorGuidance`, `preview_samples`, `diagnose_auth_error`, `MICROSOFT_LOGIN_PROGRESS`).
- `packages/oneclient_auth/src/data.rs`: `AccountKind`, `MicrosoftLoginSession`, `BrowserLogin`, `DeviceCodeLogin`, `MinecraftAccount` + `is_microsoft`/`is_offline`/`needs_sign_in`.
- `packages/oneclient_auth/src/service.rs`: `MICROSOFT_LOGIN_PROGRESS`, `PendingLogin`, `begin/finish/cancel_microsoft_login`, `add_offline_account`, `renew_token` (MSA refresh), `has_microsoft_account`, `mark_signed_out`, `corrupt_refresh_token` + MSA tests.
- `packages/oneclient_auth/src/store.rs`: `has_microsoft_account`, `add_offline_account`, `insert_offline_account`, `mark_signed_out`, `corrupt_refresh_token`, `is_transient_auth_error`, `default_account` offline gate.
- `packages/oneclient_auth/src/error.rs`: `MinecraftAuthError`, `MinecraftAuthStep`, `friendly_xbox_error`, `OfflineRequiresMicrosoft`, `InvalidOfflineUsername`, `LoginCancelled` (+ keep/adapt `SessionExpired`).
- `packages/oneclient_auth/Cargo.toml`: description says "Microsoft/Xbox/Minecraft authentication"; `md-5` only exists for offline UUIDs.

### 6c. App (oneclient_app) edits
- `src/components/mod.rs` (lines ~41,121,122).
- `src/components/account_switcher.rs`, `src/components/lobby/mod.rs` (~342,356,359,416,525-532), `src/components/control_center.rs` (~120,123,268-308), `src/components/navbar/app_navbar.rs` (~329), `src/components/status_bar.rs` (~121).
- `src/view/onboarding/account.rs`, `src/view/app/settings/accounts.rs` (~94,147,420-639), `src/view/app/debug.rs` (~1237-1304), `src/view/app/wardrobe/page.rs` (~888).
- `src/hooks/queries/auth.rs` (all MS mutations + `accounts_have_microsoft`), `src/hooks/queries/mod.rs` (~52-54), `src/hooks/mod.rs` (~84-89), `src/hooks/queries/wardrobe.rs` (~174-196,1165-1478 access-token use), `src/hooks/chat.rs` (~1753), `src/hooks/actions.rs` (~238-306,2947-2967).
- `src/events.rs` (~212 MICROSOFT_LOGIN_PROGRESS), `src/notifications.rs` (~768).
- Sentry: `src/main.rs` (~240 `reporting::init`), `src/view/app/settings/launcher.rs` (`crash_reporting` toggle + strings), `src/view/onboarding/summary/mod.rs` (`SentryExclusion` usage).
- Discord RPC: `src/view/app/settings/launcher.rs` toggle/strings, `src/hooks/actions.rs` (~238-306 `state.discord.set_enabled`), `src/components/control_center.rs` toggle (~268-308).

### 6d. Core (oneclient_core) edits
- `src/error.rs`: `AuthError(#[from] oneclient_auth::AuthError)` (~48), `auth_guidance()` (~89-103), `SentryExclusion` trait + impls (~137-202) and the test at ~241.
- `src/state.rs`: `auth` field, `discord` field/spawn/shutdown (lines ~15,33,41,84-91,106,219).
- `src/game/launch.rs` (~29,503 access_token, 625,830 discord presence), `src/game/reattach.rs` (~19,177).
- `src/sync/mod.rs` (~13,135 `AccountKind::Microsoft` filter), `src/sharing/mod.rs` (~6), `src/sharing/http.rs` (~6,208,220).
- `src/logger.rs` (sentry-tracing layer ~87-101,201-246; target filter "oneclient_discord" ~24), `src/lib.rs` (~44,100 exports), `src/dev.rs` (~295).
- `src/clusters/prepare.rs` (~98 `sentry = false` field), `src/game/diagnosis.rs` (heap text only - not auth).
- `examples/launch_game.rs` (~22 `add_offline_account`).

### 6e. Common / net / mc
- `oneclient_common/src/constants.rs`: `MICROSOFT_CLIENT_ID`, `MINECRAFT_SCOPES`, `SENTRY_DSN` (+ `ONECLIENT_SENTRY_DSN`), `DISCORD_CLIENT_ID`, `LAUNCHER_LABEL`.
- `oneclient_common/src/consent.rs`: gated `sentry.io` domain + tests (~4,65,82).
- `oneclient_common/src/paths.rs`: `auth_file()` stays (metadata only; tokens move to keychain in Step 2).
- `oneclient_mc/src/arguments.rs`: access-token substitution (~198-404) and `performance_flags` (~88-151); `oneclient_mc/src/profile.rs` uses access_token HTTP calls; `oneclient_mc/src/error.rs` (~76 Sentry comment).

### 6f. Other consumers
- `packages/oneclient_polyplus/src/session.rs` (~391-495 `is_microsoft`/`AccountKind`, `access_token` JSON), `src/lib.rs` (~145), `src/instances.rs` (~106), `src/api.rs` (~281), `party.rs`, `rest.rs`.
- Workspace `Cargo.toml`: `sentry`, `sentry-tracing`, `discord-rich-presence`, and the `oneclient_discord` dependency entry.

## 7. Step-by-step plan

### Step 1 - Microsoft removal (+ Sentry + Discord RPC)
1. Delete 6a files. Remove dead modules from `oneclient_auth/src/lib.rs` and `oneclient_app/src/components/mod.rs`.
2. Reshape `data.rs`: delete `AccountKind`, `MicrosoftLoginSession`, `BrowserLogin`, `DeviceCodeLogin`; keep one account type. Keep `id`, `username`, `access_token`, `refresh_token`, `expires`, `signed_out` for now (tokens become keychain-only in Step 2). Remove `is_microsoft`/`is_offline`; `needs_sign_in()` becomes `signed_out`.
3. `service.rs`: drop MS login state + `renew_token`/MSA refresh. Keep `list/get/default/set_default/remove` and keep `account_for_launch`, `default_account_for_launch`, `refresh_account`, `refresh_all_accounts`, `check_expired_sessions` compiling - for Step 1 they return the stored account (no network); Step 2 gives them the Ely.by refresh.
4. `store.rs`: remove `has_microsoft_account`, offline insert, `corrupt_refresh_token`; keep `mark_signed_out`/`remove_account`; retire the "Microsoft" wording in logs.
5. `error.rs` (auth + core): remove Xbox/MSA variants, `OfflineRequiresMicrosoft`, `InvalidOfflineUsername`, `LoginCancelled`, `auth_guidance`, `diagnose_auth_error`; rename `SentryExclusion` -> a neutral `ExpectedError` (update `view/onboarding/summary/mod.rs`) and the error test.
6. Sentry: remove `sentry`/`sentry-tracing` from workspace + `oneclient_core` deps, delete `reporting.rs`, drop its `lib.rs` re-export, remove the sentry layer from `logger.rs`, remove `reporting::init` from `main.rs`, remove `SENTRY_DSN`, `crash_reporting` setting + UI toggle + i18n keys, `sentry.io` consent gating + tests, and the `sentry = false` tracing fields.
7. Discord RPC: remove workspace dep + `oneclient_discord` member, delete the crate, drop `discord` from `LauncherState`/`lib.rs`/`dev.rs`, remove presence calls in `launch.rs`/`reattach.rs`, remove `discord_enabled` setting + UI toggles + i18n keys, remove the logger target filter. KEEP `DISCORD_URL`, the crash-dialog Discord card and the Discord icon/badges (support links, not RPC).
8. App UI: remove MS login component/hooks/mutations; replace `accounts_have_microsoft` with a signed-in check; make account switcher/list/add flows reference Ely.by (button can be a documented placeholder until Step 2); remove the offline-account UI and `kind_label` Microsoft/Offline strings; update `lobby`, `navbar`, `status_bar`, `debug`, `wardrobe` guards.
9. Update `oneclient_polyplus`, `oneclient_core::sync`, `oneclient_core::sharing` filters from `AccountKind::Microsoft && !signed_out` to `!signed_out`.
10. Update `oneclient_core/examples/*`. Re-read every touched file. `git add -A && git commit`. Update HANDOFF. STOP.

### Step 2 - Ely.by
1. Add `keyring = { version = "=3.6.3", features = ["windows-native"] }` to `packages/oneclient_auth/Cargo.toml` (cached locally). Run `cargo metadata --format-version 1 > NUL` (or `cargo generate-lockfile`) in the project root to add it to `Cargo.lock`. Non-Windows builds fall back to keyring's in-memory mock (target is Windows x64). Never log tokens.
2. New `oneclient_auth/src/ely.rs`: base `https://authserver.ely.by/auth`; `authenticate`, `refresh`, `validate`, `invalidate`, `signout`; `Content-Type: application/json`; 2FA by sending `username` = email and `password` = `"password:token"`. Response structs (`accessToken`, `clientToken`, `selectedProfile` with `id`/`name`, `availableProfiles`) and a pure `parse_authenticate_response(&str)` producing an account - this satisfies task item 5 (unit test in the module or `tests/ely.rs`).
3. New `oneclient_auth/src/keychain.rs`: service `org.mylauncher.MyLauncher`, user = account UUID; store access + refresh token in the OS keychain. Mark `MinecraftAccount.access_token`/`refresh_token` `#[serde(skip, default)]` so `auth.json` can never contain them; load them from the keychain in `AuthService::load` and write on login/refresh/remove.
4. AuthService: `add_ely_account(username, password)`, `refresh_account`/`refresh_all_accounts`/`check_expired_sessions` via Ely.by refresh; `account_for_launch` refreshes silently and, on a connect/timeout error, returns the stored account so the launch still works (mark `signed_out` only on a real rejected refresh).
5. authlib-injector: download `authlib-injector.jar` from its GitHub releases once into the launcher data dir, cache it, verify it exists, and pass `-javaagent:<abs path>=https://authserver.ely.by/api/authlib-injector` when building JVM args (`oneclient_mc/src/arguments.rs` / `oneclient_core/src/game/launch.rs`).
6. UI: "Add Ely.by account" dialog (username/email + password, hint that 2FA is `password:token`), "Remove account", account switcher wired to it, Ely.by head/skin in the account card (skinsystem `https://skinsystem.ely.by/skin/<uuid>.png` or the `/textures/<uuid>` JSON; replace Mojang skin fetches in `hooks/queries/skin.rs` / wardrobe where needed).
7. Update `constants.rs` (remove MS constants, add Ely.by URLs), `oneclient_mc/src/profile.rs` where it used Mojang session auth.
8. Re-read touched files. `git add -A && git commit`. Update HANDOFF. STOP.

### Step 3 - Low-end tuning (4 GB RAM)
1. `LauncherSettings`: add `low_performance_mode: bool` default `true`. Keep `animations_enabled`; treat effects off as `!low_performance_mode && animations_enabled`.
2. Heap: `oneclient_common/src/memory.rs` add a low-end max = `min(2048, total_ram_mb / 2)`; use it as the default global `mem_max` (or resolve it at launch when low mode is on and the user has not overridden `mem_max`).
3. `oneclient_mc/src/arguments.rs::performance_flags`: `-Xms{min(512, mem_max)}M`; skip all GC flags when `is_collector_flag` matches a custom arg; otherwise `-XX:+UseSerialGC` when `mem_max < 2048`, else `-XX:+UseG1GC` (+ existing G1 tuning); NEVER ZGC (delete the ZGC branch, `ZGC_MIN_HEAP_MB`, `ZGC_RAM_PER_HEAP` and their tests, replace with Serial/G1 tests).
4. Download concurrency: add an in-flight limit to `NetConfig` (`oneclient_net/src/config.rs`) and use it instead of `MAX_INFLIGHT_REQUESTS` in `oneclient_net/src/service.rs`; set it to 4 from `settings/mod.rs::net_config()` when low mode is on (and make `max_concurrent_requests` actually do something).
5. UI: add the "Low performance mode" toggle (settings file only, no DB), and gate animations (`motion.rs`), `backdrop_blur`/`blur` and `shadow`/`backdrop_shadow` calls on the low-effects flag. ~22 app files call `.shadow(...)`/`.backdrop_blur(...)`; a small global helper toggled from settings (pattern: `theme::colors::apply`) plus a `use_low_performance()` hook keeps this targeted.
6. Workspace `Cargo.toml` `[profile.release]`: `opt-level = "s"`, `lto = "thin"`, keep `codegen-units = 1`, `panic = "abort"`, `strip = true`. Check `release-profiling`/`release-fastprofiling` still inherit sanely.
7. Commit + HANDOFF + STOP.

### Step 4 - Branding (MyLauncher)
1. `packages/oneclient_app/Cargo.toml`: `product-name = "MyLauncher"`, `identifier = "org.mylauncher.MyLauncher"`, update `long-description`; NSIS text/label updates as needed; the binary stays `oneclient_app` (packager `binaries` + CI reference it).
2. `packages/oneclient_app/build.rs`: `ProductName`/`FileDescription` = "MyLauncher"; keep `OriginalFilename`/`InternalName` matching the real binary name (or update CI in lockstep).
3. `packages/oneclient_app/src/constants.rs`: `WINDOW_TITLE = "MyLauncher"`; `WINDOW_APP_ID` to the new identifier; updater/RELEASES URLs — decide (leave pointing at the original releases unless the user says otherwise).
4. `oneclient_common/src/constants.rs::LAUNCHER_LABEL` -> "MyLauncher v..."; `oneclient_app/Cargo.toml` description; other crate descriptions that say OneClient.
5. Distribution: `distribution/flatpak/org.polyfrost.OneClient.*` -> `org.mylauncher.MyLauncher.*` (+ app id inside), `distribution/linux/org.polyfrost.oneclient.template`, AUR/copr/nix package names and windows `bundle-crt.py` if it hardcodes the name.
6. README: rename to MyLauncher, KEEP GPL-3.0 and an explicit credit/link to Polyfrost/OneLauncher. Do not remove `LICENSE`/`ATTRIBUTION.md`.
7. Commit + HANDOFF + STOP.

### Step 5 - Final leftover search
- grep the workspace for: `Microsoft|Xbox|msa|MSA|AccountKind|offline_account|OfflineRequiresMicrosoft|sentry|Sentry|crazy`, `discord_enabled|DiscordRpc|oneclient_discord`, `OneClient|org.polyfrost`, and merge markers `<<<<<<<|=======|>>>>>>>`.
- Fix leftover unused imports, non-exhaustive `match` arms, callers of deleted functions, and any token still written to `auth.json` or logged.
- Confirm `keys`/`secrets` never appear in tracing fields (search `tracing::` near token usage and any `#[derive(Debug)]` holding a token).

## 8. Design decisions already made

- Keychain: use the `keyring` 3.6.3 crate with the `windows-native` feature (Windows Credential Manager = OS keychain). Non-Windows targets fall back to keyring's in-memory mock; target is Windows x64 so that is acceptable and must be documented in code comments.
- `auth.json` keeps account metadata only. Token fields become `#[serde(skip, default)]` so serialization can never leak them; keychain is the source of truth. Logs must never include tokens (only usernames/ids as today).
- `AccountKind` is deleted entirely (Ely.by is the only type). Guards become `signed_out` checks.
- `MinecraftAccount` remains the single account shape; no DB rows change.
- Low-performance GC rule replaces the ZGC/G1 logic globally (not just in low mode): never ZGC; SerialGC if heap < 2 GB, else G1GC; skipped entirely if the user already passed a GC flag.
- Download concurrency is plumbed through `NetConfig` rather than a hardcoded const so low mode can use 4.

## 9. Gotchas

- The clone is nested one level under the session cwd; always run cargo/git from `C:\Users\sankeerth\Downloads\OneLauncher-main\OneLauncher-main`.
- No compiler: every change must be justified by searching all use sites. `oneclient_core/src/dev.rs` constructs `LauncherState` literally, so any field add/remove breaks it.
- `oneclient_auth/tests/offline.rs` and `oneclient_core/examples/auth_msa.rs` reference deleted APIs; delete or rewrite them in Step 1.
- `SentryExclusion` is not only a Sentry concern: `view/onboarding/summary/mod.rs` uses `is_sentry_excluded()` for expected IO/DB failures. Rename it, do not just delete it.
- `DISCORD_URL`/Discord icon/crash-dialog card are support links, not RPC. Only the rich-presence integration is removed.
- `microsoft_java.rs`, `microsoft_java_prompt.rs`, `oneclient_java/src/vendors/microsoft.rs` are the Microsoft-built OpenJDK vendor. UNRELATED to Microsoft login - keep.
- `max_concurrent_requests` is currently unused outside tests; the real limit is `MAX_INFLIGHT_REQUESTS = 64` in `oneclient_net/src/service.rs`.
- Deleting `oneclient_discord` requires removing it from workspace `[workspace.dependencies]` AND `members` (members is `packages/*`, so just delete the dir) AND from `oneclient_core/Cargo.toml`.
- `Cargo.lock` has no `keyring` entry. Update the lock with cargo (network works) in Step 2. CI does not use `--locked`.
- Non-Windows keyring mock is non-persistent; if a future step needs Linux/macOS persistence, add `linux-native-sync-persistent`/`apple-native` features.
- Ely.by has no separate refresh token: `access_token` and `refresh_token` hold the same Yggdrasil token. `client_token` is generated locally and kept only in the keychain.
- `auth.json` only holds id/username/expires/signed_out now. A pre-existing Microsoft `auth.json` loads with empty tokens and shows as signed out; remove those entries in Settings > Accounts.
- The binary is still `oneclient_app` (CI, packager `binaries`, rpm assets and updater all reference it); only the display name changed. Renaming the binary would require touching every workflow and packaging path.
- The data directory, `ClusterKind::OneClient`, export format and share-code names are unchanged to keep existing installs and the wire format working.
- The updater endpoint still points at Polyfrost/OneLauncher releases; MyLauncher has no release feed of its own yet.
- The upstream release/publish workflows were deleted; only the Windows x64 build remains. Re-add installer/signing jobs if more than the raw exe is needed.
- Poly+ party/chat login (`oneclient_polyplus/src/session.rs`) joins through Mojang's session server, so it will not authenticate with an Ely.by token until an Ely.by join path exists.
- A signed-out account is hydrated from the keychain but its access token is cleared again before launch, so the game never receives a token the server already rejected.
- Low-performance mode clamps an explicit profile `mem_max` down to `low_end_mem_max()`; this is intentional (it is a mode, not just a default). Users who need more can turn the mode off.
- `effects::low_performance()` is a process-wide atomic set in `OneClientApp::render` (and once in `main`), so a toggle applies on the next frame without threading state through every component.
- Wardrobe skin/cape upload still calls Mojang profile endpoints (`oneclient_mc/src/profile.rs`); out of scope for this migration and will fail with Ely.by tokens. Reading the head/skin uses Ely.by's skin system.
- Respect GPL-3.0 throughout; the README rename must keep the Polyfrost/OneLauncher credit.

---

## 10. Step 1 checklist (copy/paste when starting)

- [x] Delete: auth/msa.rs, auth/diagnostics.rs, auth/offline.rs, auth/tests/offline.rs, core/examples/auth_msa.rs, app/components/microsoft_login.rs, core/reporting.rs, oneclient_discord/.
- [x] auth/src/lib.rs, data.rs, service.rs, store.rs, error.rs, Cargo.toml.
- [x] core/src/error.rs, state.rs, game/launch.rs, game/reattach.rs, sync/mod.rs, sharing/mod.rs, sharing/http.rs, logger.rs, lib.rs, dev.rs, clusters/prepare.rs, examples/launch_game.rs.
- [x] common/src/constants.rs, consent.rs.
- [x] app: components/mod.rs, account_switcher.rs, lobby/mod.rs, control_center.rs, navbar/app_navbar.rs, status_bar.rs, view/onboarding/account.rs, view/app/settings/accounts.rs, view/app/debug.rs, view/app/wardrobe/page.rs, view/app/settings/launcher.rs, view/onboarding/summary/mod.rs, hooks/queries/auth.rs, hooks/queries/mod.rs, hooks/queries/wardrobe.rs, hooks/mod.rs, hooks/chat.rs, hooks/actions.rs, events.rs, notifications.rs, main.rs.
- [x] polyplus: session.rs, lib.rs, instances.rs, api.rs.
- [x] workspace Cargo.toml (sentry, sentry-tracing, discord-rich-presence, oneclient_discord).
- [x] Re-read each file; grep for deleted symbols; `git add -A && git commit`; update HANDOFF; STOP.
