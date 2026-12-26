# <img src="src-tauri/icons/icon.png" alt="" width="40" align="top"> AirPlay Receiver

Mirror an iPhone screen to a Windows PC over AirPlay. [UxPlay](https://github.com/FDH2/UxPlay) handles the protocol and shows the video; this app (Tauri 2 + Rust) drives it. The interface is in French.

## Install

1. Download `AirPlayReceiver-Setup-x.y.z.exe` from the [latest release](https://github.com/LeoRoure/AirPlayReceiver/releases/latest) and run it. The installer is not signed with a Windows certificate, so SmartScreen shows a warning ("More info", then "Run anyway"). The SHA-256 checksum is in `SHA256SUMS.txt`.
2. UxPlay is **not** included. Build it once with [`scripts/build-uxplay.ps1`](scripts/build-uxplay.ps1) (installs MSYS2 and GStreamer, large download):
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\build-uxplay.ps1
   ```
3. Open the app. If it warns about the firewall, set your network to **Private** and click the button.
4. On the iPhone, on the same router: Control Center, Screen Mirroring, **Mon PC**.

The **Mettre à jour** button turns blue when a new version is available.

## What it does

- Start and stop the receiver, connection status, log with copy button
- 4K H.265 at 60 FPS by default, adjustable
- Tray icon; Ctrl+Alt+A start/stop, Ctrl+Alt+R restart, Ctrl+Alt+O open; Alt+Enter full screen in the video window
- Restarts UxPlay if it crashes, and kills it when the app closes

Mirroring is one-way: the PC cannot control the iPhone.

## UxPlay command

```
uxplay -n "Mon PC" -nh -s 3840x2160@60 -fps 60 -p -nohold -vs d3d12videosink -vsync no -h265
```

Ports: TCP 7000, 7001, 7100; UDP 6000, 6001, 7011.

## Development

```powershell
cargo test --manifest-path src-tauri\Cargo.toml
```

Publishing a version (first bump `version` in `src-tauri/Cargo.toml`, then commit):

```powershell
powershell -File scripts\release.ps1 -Notes "What changed"
```

The update signing key lives in `%USERPROFILE%\.airplayreceiver`. Back it up: without it, installed copies can no longer be updated.

UxPlay is licensed under GPL v3 and is not distributed here.
