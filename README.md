# Octopus Launcher

[English](README.md) | [Polski](README.pl.md)

Open-source Minecraft (Java Edition) launcher built with Tauri v2, Rust, and React (TypeScript, Vite).

- Author: Dominik Koczwara (`Sqllmy`)
- License: GNU GPL-3.0 (see `LICENSE`)
- Repository: https://github.com/Sqllmy/octopus-launcher
- Website: https://octopus.sqllmy.com
- Roadmap: https://trello.com/b/hcJs9MOt/octopus-launcher (also available live inside the launcher)

## Features

- Isolated instances (separate folders for mods, worlds, and settings) with support for Vanilla, Fabric, Forge, and NeoForge.
- Browser and installer for mods, modpacks, shaders, and resource packs from Modrinth, CurseForge, and FTB.
- Favorite sets (mods, shaders, resource packs) with filtering by Minecraft version and loader.
- Mod update checker and updater, both per instance and globally, via a background task queue.
- Microsoft and offline accounts, skin library with a 3D preview.
- Live Roadmap tab synced directly with the public Trello board.
- UI themes (light, dark, neutral, and custom themes).
- 31 built-in languages (`ar`, `bg`, `cs`, `da`, `de`, `el`, `en`, `es`, `fi`, `fr`, `hr`, `hu`, `id`, `it`, `ja`, `ko`, `lt`, `nl`, `no`, `pl`, `pt`, `ro`, `ru`, `sk`, `sr`, `sv`, `tr`, `uk`, `vi`, `zh-cn`, `zh-tw`) as `key,value` CSV files in `custom/locales/`. Files can be edited manually; missing keys are appended on startup without overwriting your changes. Additional `*.csv` files are automatically detected as extra languages.

## Download

Releases are available under [GitHub Releases](https://github.com/Sqllmy/octopus-launcher/releases). Two update channels are provided:

- `Release` – `x.x.x` versions: stable releases.
- `NotR` (Not Release) – `x.x.x-notr.x` versions: public test builds with the latest changes, without stability guarantees.

The update check channel can be selected in Settings.

## Building from Source

Requirements: Node.js, Rust (stable), and Tauri v2 system prerequisites (https://v2.tauri.app/start/prerequisites/).

```bash
npm install
npm run tauri dev
npm run tauri build
