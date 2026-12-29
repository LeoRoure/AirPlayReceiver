# <img src="src-tauri/icons/icon.png" alt="" width="40" align="top"> AirPlay Receiver

Mirror an iPhone screen to a Windows PC over AirPlay. [UxPlay](https://github.com/FDH2/UxPlay) handles the protocol and shows the video; this app (Tauri 2 + Rust) drives it. The interface is in French.

## Install

1. Download `AirPlayReceiver-Setup-x.y.z.exe` from the [latest release](https://github.com/LeoRoure/AirPlayReceiver/releases/latest) and run it. The installer is not signed with a Windows certificate, so SmartScreen shows a warning ("More info", then "Run anyway"). The SHA-256 checksum is in `SHA256SUMS.txt`.
2. Accept the administrator prompt: it lets the iPhone reach the receiver through the Windows firewall, from your local network only.
3. Open the app. On the iPhone, on the same router: Control Center, Screen Mirroring, **Mon PC**.
4. The first time, type on the iPhone the 4-digit code shown by the app. Known iPhones are not asked again.

The code can be switched off in the settings; then any device on the same network can display its screen on the PC.

Nothing else to install: UxPlay and GStreamer are included.

The version number, bottom right, offers the update when a new version is available.

## What it does

- Start and stop the receiver, connection status, log with copy button
- 1080p at 60 FPS by default, up to 4K (H.265)
- Tray icon; Ctrl+Alt+A start/stop, Ctrl+Alt+R restart, Ctrl+Alt+O open; Alt+Enter full screen in the video window, R turns the picture by 90° (the iPhone camera app never rotates its screen)
- The video window follows the iPhone when it rotates
- On connection, the iPhone of the home screen lifts off and becomes the video window, sized to the screen and named after the device
- Restarts UxPlay if it crashes, and kills it when the app closes
- Ctrl+K command palette, dark and light finishes

Mirroring is one-way: the PC cannot control the iPhone.

## UxPlay command

```
uxplay -n "Mon PC" -nh -s 1920x1080@60 -fps 60 -p -nohold -vs d3d12videosink -vsync no -h265 -pin -reg <file> -key <file>
```

Ports: TCP 7000, 7001, 7100; UDP 6000, 6001, 7011.

## Development

```powershell
cargo test --manifest-path src-tauri\Cargo.toml
```

To build the bundled UxPlay (once, on the PC that publishes): `scripts\build-uxplay.ps1`, which installs MSYS2 and GStreamer. `release.ps1` then packs them into the installer.

Publishing a version (first bump `version` in `src-tauri/Cargo.toml`, then commit):

```powershell
powershell -File scripts\release.ps1 -Notes "What changed"
```

The update signing key lives in `%USERPROFILE%\.airplayreceiver`. Back it up: without it, installed copies can no longer be updated.

To put a password on that key (the key pair stays the same, so installed copies still update), run this once. `release.ps1` then asks for the password.

```powershell
cargo run --release --manifest-path scripts\protect-key\Cargo.toml
```

## Licences

The installer includes [UxPlay](https://github.com/FDH2/UxPlay) (GPL v3) and, from MSYS2, GStreamer, FFmpeg and their libraries. Their licences and source links are installed in `uxplay\licenses`; the UxPlay source is attached to each release.
