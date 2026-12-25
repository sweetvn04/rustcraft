<p align="center">
  <img src="packaging/icons/hicolor/256x256/apps/horizon.png" alt="Rustina Launcher" width="112">
</p>

<h1 align="center">Rustcraft · Rustina Launcher</h1>

<p align="center">
  <b>Personal offline &amp; portable MaiCoRap 26.4.1 launcher in Rust.</b>
</p>

<p align="center">
  Maintained by <a href="https://github.com/sweetvn04">sweetvn</a> · Based on <a href="https://github.com/horizon-rust/horizon">Horizon</a>.
</p>

<p align="center">
  <b>English</b> · <a href="README.vi.md">Tiếng Việt</a>
</p>

<p align="center">
  <img src="docs/media/readme/hero-lookout.webp" alt="Horizon in-game view over a village" width="100%">
</p>

<p align="center">
  <img src="docs/media/readme/signs.webp" alt="3.5x faster start, 38% more FPS, and Mod API" width="100%">
</p>

---

## Highlights

- **Rustina Launcher Branding:** Custom Penny icon set (Linux PNG/SVG &amp; Windows ICO), `Rustina Launcher` titlebar/about card (`by sweetvn`), and the built-in **Rustina** crimson dusk theme preset.
- **Portable Mode:** Automatically detects `launcher/` + `game/` beside the executable (or inside `bin/`, or via an empty `.portable` marker) so the launcher runs directly without wrapper scripts and skips host `.desktop`/CLI auto-installs.
- **Offline Profiles, Skins &amp; Capes:** Manage offline player names, custom skins (`classic` / `slim`), and capes in **Settings › Accounts**, with self-updates disabled (`self_update_allowed() -> false`) to keep custom builds intact.
- **Focused UI &amp; CI Builds:** Hides external community links and online-only Wardrobe/Shop tabs while keeping **Versions**, **Servers**, **Mods**, and manual GitHub Actions builds (`.github/workflows/manual-launcher.yml`, `manual-build.yml`).

---

## Installation &amp; Portable Setup

### 1. Run a prebuilt binary (Linux &amp; Windows)

1. Download the launcher artifact from **Actions › Manual Launcher Build &amp; Test** (`rustcraft-launcher-linux.tar.gz` or `rustcraft-launcher-win.zip`).
2. Extract it into your portable folder, then choose one of the two layouts:
   - **Fresh portable folder:** place an empty `.portable` file next to `horizon-launcher` (or `horizon-launcher.exe`). The launcher creates `launcher/` and `game/` automatically on first launch.
   - **Existing `bin/` folder:** keep `horizon-launcher` inside `bin/` beside existing `launcher/` and `game/` folders.

```text
Rustina/
├── bin/horizon-launcher   # or horizon-launcher(.exe) directly at root
├── .portable              # optional empty marker for a fresh folder
├── launcher/              # versions, instances, settings & accounts
└── game/                  # worlds, options, mods & shaderpacks
```

3. On Linux, make the binary executable and start it:
   ```sh
   chmod +x horizon-launcher
   ./horizon-launcher
   ```
4. Inside **Rustina Launcher**:
   - Open **Settings › Accounts** to set your offline player name, skin, and cape.
   - Open **Versions** to install a Nightly game build (or import a build), then click **Prepare &amp; play** on **Home**.

*(Linux runtime libraries needed on minimal distros: `libxkbcommon`, `libwayland`/`libx11`, `libfontconfig`, `libasound2`, `libudev`, and a Vulkan/OpenGL driver.)*

### 2. Build yourself

- **GitHub Actions (recommended):** trigger `.github/workflows/manual-launcher.yml` (launcher) or `.github/workflows/manual-build.yml` (client) on `custom`.
- **Local Rust build:**
  ```sh
  git clone git@github.com:sweetvn04/rustcraft.git
  cd rustcraft
  cargo build --manifest-path launcher/Cargo.toml --release
  ```

---

## Branch Structure

- `base`: clean mirror of selected `upstream/nightly/build-...` snapshots.
- `feat/*`: isolated customizations (`feat/offline-launcher`, `feat/ci`, `feat/voicechat`).
- `custom`: default build branch combining `feat/offline-launcher` + `feat/ci`.

---

## Credits &amp; Upstream

All core game engine, server, modding platform, showcase art, and launcher foundations come from **[Horizon](https://github.com/horizon-rust/horizon)**, founded by [Ludovic Marie](https://lu4ovic.com) and built by the [Horizon Team and contributors](https://github.com/horizon-rust/horizon/graphs/contributors).

- Upstream docs: [docs/README.md](docs/README.md) · [Build guide](docs/native-client.md#run-from-a-checkout)
- Licence: [GNU LGPL v3 or later](LICENSE) · [MIT (pre-move code)](LICENSES/MIT.txt) · [Third-party notices](THIRD_PARTY_NOTICES.md)

*NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT. Minecraft is a trademark of Mojang Synergies AB; its code and assets belong to Mojang and Microsoft under the [Minecraft EULA](https://www.minecraft.net/en-us/eula).*
