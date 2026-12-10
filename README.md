<p align="center">
  <img src="docs/banner.png" alt="FIG Light: Facebook and Instagram in one light Windows app" width="100%">
</p>

<p align="center">
  <a href="https://github.com/larpgod-bonjour/fig-light/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/larpgod-bonjour/fig-light?style=for-the-badge&color=2d88ff&label=Download"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0b0d12?style=for-the-badge&logo=windows&logoColor=white">
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/github/license/larpgod-bonjour/fig-light?style=for-the-badge&color=e1306c"></a>
  <img alt="Built with Rust" src="https://img.shields.io/badge/Built%20with-Rust-ff9a3d?style=for-the-badge&logo=rust&logoColor=white">
</p>

<p align="center">
  <b>Facebook and Instagram side by side, in a small, fast window of their own.</b><br>
  No heavy browser tabs. No tracking. About 1.5&nbsp;MB.
</p>

<p align="center">
  <a href="https://github.com/larpgod-bonjour/fig-light/releases/latest"><b>⬇ Download FIG Light</b></a>
  &nbsp;·&nbsp; <a href="#-features">Features</a>
  &nbsp;·&nbsp; <a href="#-screenshots">Screenshots</a>
  &nbsp;·&nbsp; <a href="#-get-started">Get started</a>
  &nbsp;·&nbsp; <a href="#-privacy">Privacy</a>
</p>

<p align="center">
  <img src="docs/demo.gif" alt="FIG Light: accounts, Facebook feed, chats, Instagram and the light theme" width="92%">
</p>

> [!NOTE]
> FIG Light is an independent, unofficial app. It is not made, endorsed or supported by Meta, Facebook or Instagram.
> It shows the normal facebook.com and instagram.com websites, and you sign in on their own pages.
> *Names, photos and posts in these screenshots are blurred on purpose.*

## ✨ Features

| | |
|---|---|
| 🔀 **Facebook + Instagram together** | One click (or one shortcut) to switch between them, each with its own clean sidebar. |
| 🪶 **Light and quick** | Uses the Edge engine already in Windows, drawn without the graphics card to use about half the memory (turn **Graphics acceleration** on in the tray menu for smoother video). Uses even less when it sits in the tray. |
| 🔐 **Stays signed in** | Close it or restart your PC: you're still signed in next time, as in a browser. If Facebook signs you out every time you quit, turn on **Stay signed in after quitting** in the tray menu. |
| 👥 **Several accounts** | Personal, work, a shop page… each with its own separate sign-in. |
| ⬇️ **Download photos & videos** | Right-click → *Download photo* / *Download video*. Saved to `Downloads\FIG Light`, named after who posted it and the caption. |
| 🌗 **Dark, light or match Windows** | Change it any time with the theme button at the bottom of the sidebar. |
| 🔔 **Notifications** | A simple pop-up that only says *New message* or *New notification* and whether it's Facebook or Instagram, never what was said. Badges for both apps in the sidebar, plus a count on the tray icon. |
| ✨ **Taskbar ping** | The taskbar icon pulses on every new notification: blue for Facebook, orange-to-purple for Instagram. It shows **F** or **IG** for what is open, with a red unread count. |
| 📞 **Calls** | Voice and video calls open in their own FIG Light window, with camera and microphone ready. |
| 📴 **Works offline** | Pages you've viewed are saved, so you can still read them without internet. |
| 🚀 **Guided first start** | Terms, look, where to keep your accounts, Desktop/Start shortcuts, then sign in. |

## 📸 Screenshots

<p align="center"><img src="docs/taskbar-glow.gif" alt="The taskbar icon glowing blue for Facebook and orange-purple for Instagram" width="300"><br><sub>Taskbar ping on new notifications</sub></p>

<table>
  <tr>
    <td width="50%"><img src="docs/fb-feed.jpg" alt="Facebook feed"><p align="center"><b>Facebook</b></p></td>
    <td width="50%"><img src="docs/fb-chats.jpg" alt="Facebook chats"><p align="center"><b>Chats</b></p></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/ig-feed.jpg" alt="Instagram feed"><p align="center"><b>Instagram</b></p></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/fb-light.jpg" alt="Light theme"><p align="center"><b>Light theme</b></p></td>
    <td width="50%"><img src="docs/accounts.jpg" alt="Accounts screen"><p align="center"><b>Several accounts</b></p></td>
  </tr>
</table>

<details>
<summary><b>First-start setup</b> (click to expand)</summary>
<br>
<table>
  <tr>
    <td width="33%"><img src="docs/setup-terms.jpg" alt="Terms of use"><p align="center">1. Terms of use</p></td>
    <td width="33%"><img src="docs/setup-look.jpg" alt="Pick your look"><p align="center">2. Pick your look</p></td>
    <td width="33%"><img src="docs/setup-signin.jpg" alt="Sign in"><p align="center">3. Sign in</p></td>
  </tr>
</table>
Between steps 2 and 3 you also choose where your accounts are kept and whether to add Desktop and Start menu shortcuts.
</details>

## 🚀 Get started

1. Download **FIG-Light.exe** from the [latest release](https://github.com/larpgod-bonjour/fig-light/releases/latest).
2. Double-click it. There's no installer: a short setup runs inside the app.
3. If Windows shows *"Windows protected your PC"*, click **More info → Run anyway**. This appears because the app is new and not signed with a paid certificate.

**Needs** Windows 10 or 11 with the Microsoft Edge WebView2 Runtime (already part of Windows 11; FIG Light points you to it if it's missing).

**Shortcuts:** during setup FIG Light can add itself to your Desktop and Start menu. It then keeps its own copy in `%LOCALAPPDATA%\Programs\FIG Light`, so the shortcuts keep working after you clean out Downloads. To **pin it to the taskbar**, right-click its taskbar icon → **Pin to taskbar** (Windows doesn't let apps pin themselves). You can add the shortcuts later from the tray icon menu.

<details>
<summary><b>Keyboard shortcuts</b></summary>

| Keys | Facebook | Instagram |
|---|---|---|
| `Ctrl+1` | Home | Home |
| `Ctrl+2` | Chats | Messages |
| `Ctrl+3` | Stories | Reels |
| `Ctrl+4` | Reels | Explore |
| `Ctrl+5` | Marketplace | Notifications |
| `Ctrl+6` | Groups | Profile |
| `Ctrl+7` | Friends | |
| `Ctrl+8` | Notifications | |
| `Ctrl+9` | Profile | |

</details>

## 🔒 Privacy

- **No servers, no accounts, no tracking.** FIG Light sends nothing to its developer.
- **Nothing sent to Microsoft by the built-in browser engine.** WebView2's Microsoft services (SmartScreen, translation, sync, background updates) are off, and crash reports stay on your PC instead of being uploaded.
- **Fewer Meta trackers.** Facebook's and Instagram's background analytics calls (what you see, click and scroll past, timings, performance logs) are answered inside FIG Light and never sent. The tray menu shows how many were blocked. Meta still sees what you do on its sites, as in any browser.
- **Your password never touches FIG Light.** You sign in on Facebook's and Instagram's own pages.
- **Pages are kept on a short leash.** Only Facebook, Messenger and Instagram load inside the app; camera and microphone are given without asking only to their main pages. See [SECURITY.md](SECURITY.md), which is also where to report a security problem.
- **Everything stays on your PC**: in `%LOCALAPPDATA%\fbLite`, or a folder you pick during setup (another drive or a USB stick works too).
- **Removing an account** from FIG Light deletes its data from your PC. Your Facebook or Instagram account itself is untouched.

## 🧹 Uninstall

1. In FIG Light, remove your accounts (**Switch account → ⋯ → Remove**) to delete their data.
2. Quit FIG Light from the tray icon.
3. Delete the FIG Light shortcuts, the folder `%LOCALAPPDATA%\Programs\FIG Light`, and `%LOCALAPPDATA%\fbLite`.

## 🛠 Build it yourself

Install [Rust](https://rustup.rs), then in PowerShell:

```powershell
.\build.ps1
```

The app appears in `dist\FIG Light.exe`. Developer switches for testing (remote debugging and so on) need `cargo build --release --features dev`; release builds ignore them. The optional browser extension that opens Facebook links in FIG Light is in [`extension/`](extension/README.txt).

## 📄 Terms and license

Using FIG Light means accepting the [Terms of Use](TERMS.md), which the app also shows the first time it opens. In short: be respectful, only download what you have the right to keep, and the app comes with no warranty.

The code is open source under the [MIT License](LICENSE).

<p align="center"><img src="docs/icon.png" width="56" alt="FIG Light icon"><br><sub>Made for people who just want Facebook and Instagram, without the rest of the browser.</sub></p>
