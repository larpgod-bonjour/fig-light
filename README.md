# FIG Light

**Facebook and Instagram in one light Windows app.**

FIG Light is a small desktop app (about 1.5 MB) that opens Facebook and Instagram in their own window, with a clean sidebar, instead of a heavy browser tab.

> FIG Light is an independent project. It is not made, endorsed or supported by Meta, Facebook or Instagram.
> It shows the normal facebook.com and instagram.com websites; your sign-in goes straight to them.

## Features

- **Facebook and Instagram together.** Switch between them from the sidebar, with Feed, Chats, Reels, Notifications and more one click away (Ctrl+1 to Ctrl+6).
- **Quick setup.** The first time you open it, FIG Light walks you through the terms, light or dark look, where to keep your accounts, shortcuts, and signing in.
- **Dark, light or match Windows.** Switch any time with the theme button at the bottom of the sidebar.
- **Light.** Uses the Edge engine already built into Windows, starts fast, and uses less memory when it sits in the background.
- **Stays signed in** after you close it or restart your PC.
- **Several accounts.** Add more than one Facebook or Instagram account and switch between them.
- **Download photos and videos.** Right-click a photo or video and choose *Download photo* or *Download video*. Files go to `Downloads\FIG Light`.
- **Notifications** for new messages and alerts, with a count on the tray icon.
- **Saves for offline.** Read pages you saved even without internet.
- **Open Facebook links in FIG Light.** An optional browser extension sends Facebook links from Edge or Chrome to the app (see `extension/README.txt`).

## Download and install

1. Go to the [latest release](https://github.com/larpgod-bonjour/fig-light/releases/latest) and download **FIG-Light.exe**.
2. Double-click it. There is no installer: setup happens inside the app.
3. Windows may show *"Windows protected your PC"* because the app is new and not signed with a paid certificate. Click **More info**, then **Run anyway**.

Needs Windows 10 or 11 with the Microsoft Edge WebView2 Runtime (already included in Windows 11; FIG Light will point you to the download if it is missing).

During setup you can add FIG Light to your Desktop and Start menu. FIG Light then keeps its own copy in `%LOCALAPPDATA%\Programs\FIG Light`, so the shortcuts keep working after you clean out Downloads. To pin it to the taskbar, right-click its taskbar icon and choose **Pin to taskbar** (Windows doesn't let apps pin themselves). You can add the shortcuts later from the tray icon menu.

Your settings and sign-ins stay on your own PC: in `%LOCALAPPDATA%\fbLite`, or in the folder you choose during setup (for example another drive or a USB drive). FIG Light has no servers and collects nothing.

## Uninstall

1. In FIG Light, remove your accounts (Switch account → ⋯ → Remove) to delete their data.
2. Quit FIG Light from the tray icon.
3. Delete the FIG Light shortcuts, the folder `%LOCALAPPDATA%\Programs\FIG Light`, and `%LOCALAPPDATA%\fbLite`.

## Build it yourself

Install [Rust](https://rustup.rs), then in PowerShell:

```powershell
.\build.ps1
```

The app appears in `dist\FIG Light.exe`.

## Terms

Using FIG Light means accepting the [Terms of Use](TERMS.md), which the app also shows the first time it opens. In short: be respectful, only download what you have the right to keep, and the app comes with no warranty.

## License

FIG Light is open source under the [MIT License](LICENSE). The [Terms of Use](TERMS.md) cover using the app.
