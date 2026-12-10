# Security

## Reporting a problem

Please report security problems privately, not in a public issue:
use **[Report a vulnerability](https://github.com/larpgod-bonjour/fig-light/security/advisories/new)** on this repository.
Say what you found, how to reproduce it, and which version (tray menu or file properties) you tested.
You'll get an answer, and a fixed release will credit you unless you'd rather not be named.

Only the latest release gets fixes.

## How FIG Light limits what pages can do

- **Only Facebook, Messenger and Instagram pages load inside FIG Light.** Everything else opens in your
  browser. Meta's file and sandbox domains (`fbcdn.net`, `fbsbx.com`, `facebook.net`, `cdninstagram.com`)
  carry content Meta doesn't write, so they never load inside the app.
- **Camera and microphone** are given without asking only to `www.facebook.com`, `www.messenger.com` and
  `www.instagram.com` (and Facebook's `web.` and `m.` pages). Any other page gets the normal question.
- **Messages from pages to the app** are accepted only from those main pages and from FIG Light's own
  offline viewer. Other pages, and frames inside a page, are ignored.
- **Links opened in your browser** go straight to Windows' link handler, and only plain `http`/`https`
  links without quotes, spaces or control characters.
- **Right-click Save** downloads only from Facebook's and Instagram's own picture and video servers.
- **Sign-ins** are kept exactly as Facebook and Instagram make them. A sign-in meant to end when the
  browser closes is kept only if you turn on **Stay signed in after quitting** in the tray menu.
- **Saved pages** (offline mode) are encrypted with your Windows account (DPAPI) and shown with scripts
  from the page blocked.
- **Developer switches** (remote debugging, engine options) exist only in builds made with
  `cargo build --features dev`. Release builds ignore them.

## Release files

Releases are built from this repository with `.\build.ps1`. Each release lists the SHA-256 of the exe;
check it with `Get-FileHash "FIG Light.exe"`. The exe is not code-signed yet, so Windows SmartScreen
warns about it. Building it yourself (see the README) avoids trusting a download at all.
