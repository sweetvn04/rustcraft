<p align="center">
  <img src="packaging/icons/hicolor/256x256/apps/horizon.png" alt="Rustina Launcher" width="112">
</p>

<h1 align="center">Rustcraft · Rustina Launcher</h1>

<p align="center">
  <b>Launcher Mai Cờ Ráp 26.4.1 viết bằng Rust — bản cá nhân hỗ trợ &amp; Portable.</b>
</p>

<p align="center">
  Duy trì bởi <a href="https://github.com/sweetvn04">sweetvn</a> · Dựa trên <a href="https://github.com/horizon-rust/horizon">Horizon</a>.
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Tiếng Việt</b>
</p>

<p align="center">
  <img src="docs/media/readme/hero-lookout.webp" alt="Ảnh trong game Horizon nhìn xuống ngôi làng" width="100%">
</p>

<p align="center">
  <img src="docs/media/readme/signs.webp" alt="Khởi động nhanh gấp 3.5 lần, FPS cao hơn 38% và hệ thống Mod API" width="100%">
</p>

---

## Điểm nổi bật

- **Dấu ấn Rustina Launcher:** Bộ icon Penny riêng (PNG/SVG cho Linux &amp; ICO cho Windows), thanh tiêu đề và thẻ thông tin `Rustina Launcher` (`by sweetvn`), cùng theme **Rustina** tông đỏ hoàng hôn tích hợp sẵn.
- **Portable Mode:** Tự động nhận diện thư mục `launcher/` + `game/` nằm cạnh file chạy (hoặc bên trong `bin/`, hoặc qua file rỗng `.portable`), chạy trực tiếp không cần script bọc ngoài và không ghi file `.desktop`/symlink ra máy chủ.
- **Hồ sơ, Skin &amp; Cape Offline:** Quản lý tên nhân vật offline, skin (`classic` / `slim`) và cape ngay trong **Settings › Accounts**; tắt tự cập nhật (`self_update_allowed() -> false`) để không bị ghi đè bản build cá nhân.
- **Giao diện gọn &amp; Build CI chủ động:** Ẩn các liên kết cộng đồng của upstream và tab Wardrobe/Shop chỉ dùng online, giữ lại **Versions**, **Servers**, **Mods**, cùng workflow build thủ công Linux/Windows trên GitHub Actions (`.github/workflows/manual-launcher.yml`, `manual-build.yml`).

---

## Cài đặt &amp; Thiết lập Portable

### 1. Chạy từ bản build sẵn (Linux &amp; Windows)

1. Tải artifact từ **Actions › Manual Launcher Build &amp; Test** (`rustcraft-launcher-linux.tar.gz` hoặc `rustcraft-launcher-win.zip`).
2. Giải nén vào thư mục muốn dùng, chọn 1 trong 2 cách:
   - **Thư mục portable mới:** tạo một file rỗng tên `.portable` đặt cạnh `horizon-launcher` (hoặc `horizon-launcher.exe`). Launcher sẽ tự tạo `launcher/` và `game/` ở lần mở đầu tiên.
   - **Thư mục có `bin/` sẵn:** đặt `horizon-launcher` trong `bin/` cạnh hai thư mục `launcher/` và `game/`.

```text
Rustina/
├── bin/horizon-launcher   # hoặc đặt horizon-launcher(.exe) thẳng ở thư mục gốc
├── .portable              # file rỗng tùy chọn khi tạo thư mục mới
├── launcher/              # versions, instances, settings & accounts
└── game/                  # saves, options, mods & shaderpacks
```

3. Trên Linux, cấp quyền thực thi và chạy trực tiếp:
   ```sh
   chmod +x horizon-launcher
   ./horizon-launcher
   ```
4. Trong **Rustina Launcher**:
   - Mở **Settings › Accounts** để đặt tên offline, chọn skin và cape.
   - Mở **Versions** để cài bản game Nightly (hoặc nạp bản build sẵn), sau đó bấm **Prepare &amp; play** ở **Home**.

*(Trên các distro Linux tối giản cần có sẵn: `libxkbcommon`, `libwayland`/`libx11`, `libfontconfig`, `libasound2`, `libudev`, và driver Vulkan/OpenGL.)*

### 2. Tự build

- **GitHub Actions (khuyên dùng):** chạy workflow `.github/workflows/manual-launcher.yml` (launcher) hoặc `manual-build.yml` (client) trên nhánh `custom`.
- **Build Rust trên máy:**
  ```sh
  git clone git@github.com:sweetvn04/rustcraft.git
  cd rustcraft
  cargo build --manifest-path launcher/Cargo.toml --release
  ```

---

## Cấu trúc nhánh Git

- `base`: bản sao sạch theo từng mốc `upstream/nightly/build-...` đã chọn.
- `feat/*`: các nhánh tính năng riêng (`feat/offline-launcher`, `feat/ci`, `feat/voicechat`).
- `custom`: nhánh mặc định dùng để build, gộp `feat/offline-launcher` + `feat/ci`.

---

## Ghi công &amp; Dự án gốc (Upstream)

Toàn bộ engine game, server, nền tảng mod, ảnh minh họa và kiến trúc lõi của launcher đều thuộc về dự án **[Horizon](https://github.com/horizon-rust/horizon)**, sáng lập bởi [Ludovic Marie](https://lu4ovic.com) và phát triển bởi [đội ngũ Horizon cùng các cộng tác viên](https://github.com/horizon-rust/horizon/graphs/contributors).

- Tài liệu gốc: [docs/README.md](docs/README.md) · [Hướng dẫn build](docs/native-client.md#run-from-a-checkout)
- Giấy phép: [GNU LGPL v3 trở lên](LICENSE) · [MIT (code trước khi chuyển giấy phép)](LICENSES/MIT.txt) · [Thông báo bên thứ ba](THIRD_PARTY_NOTICES.md)

*KHÔNG PHẢI SẢN PHẨM CHÍNH THỨC CỦA MINECRAFT. KHÔNG ĐƯỢC PHÊ DUYỆT HOẶC LIÊN KẾT VỚI MOJANG HAY MICROSOFT. Minecraft là thương hiệu của Mojang Synergies AB; mã nguồn và tài nguyên gốc của Minecraft thuộc quyền sở hữu của Mojang và Microsoft theo [Minecraft EULA](https://www.minecraft.net/en-us/eula).*
