<div align="center">
  <p><a href="README.md">Русский</a> · <b>English</b></p>

  <img src=".github/assets/banner.en.svg" alt="Dota 2 Config Transfer. Copy settings between Steam accounts" width="100%">

  <p>
    <a href="https://github.com/lepex1/dota2-config-transfer/releases"><img src=".github/assets/btn-site.en.svg" alt="Releases" height="40"></a>
  </p>

  <p>
    <a href="#inside"><img src=".github/assets/chip-inside.en.svg" alt="What's inside" height="32"></a>
    <a href="#screenshot"><img src=".github/assets/chip-screenshot.en.svg" alt="Screenshot" height="32"></a>
    <a href="#run"><img src=".github/assets/chip-run.en.svg" alt="Run locally" height="32"></a>
    <a href="#thanks"><img src=".github/assets/chip-thanks.en.svg" alt="Thanks" height="32"></a>
    <a href="#license"><img src=".github/assets/chip-license.en.svg" alt="License" height="32"></a>
  </p>
</div>

<h3><a name="about"></a><img src=".github/assets/h-about.en.svg" alt="About" width="100%"></h3>

Dota 2 Config Transfer copies selected settings between local Steam accounts and keeps the destination account's nickname. You can review the file list before committing to a transfer. The app backs up the destination before it writes anything.

| Item | Details |
|---|---|
| Platform | Windows x64 |
| Installation | None. Extract the ZIP and run the app |
| App language | Russian |
| Versions | [Changelog (Russian)](CHANGELOG.md) |

In the preview version, transferred hero grids appeared in-game on real accounts with Steam Cloud off. We tested restore on sample folders. In-game restore and turning Steam Cloud back on remain untested. Before your first transfer, save `Steam\userdata\<destination ID>\570` somewhere outside Steam.

The app runs from an extracted ZIP on Windows 10 22H2 x64 (build 19045), including from a folder with spaces and Cyrillic characters. We haven't tested the full workflow on clean installations of Windows 10 and 11.

<h3><a name="inside"></a><img src=".github/assets/h-inside.en.svg" alt="What's inside" width="100%"></h3>

<p align="center">
  <img src=".github/assets/features.en.svg" alt="Categories: choose what to copy. Preview: check the list of files before writing. Backups: restore settings by category." width="100%">
</p>

- [Categories](src/transfer.rs): game settings, hotkeys and quickcast, hero grids, facets, builds and guides, chat wheel, control groups, graphics and resolution, tips and item suggestions. See `GROUPS` for the full file list. The app leaves stats and Steam's `remotecache.vdf` file alone.
- The [preview](#run) shows the source, the destination, and the files that will change. If a file is missing at the source, the app leaves the destination file alone.
- The app backs up the destination's entire `570` folder. You can choose which categories to restore.

<h3><a name="screenshot"></a><img src=".github/assets/h-screenshot.en.svg" alt="Screenshot" width="100%"></h3>

<p align="center">
  <img src="assets/screenshots/transfer.en.png" alt="Russian-language preview showing four replacements: graphics settings, chat wheel, facets, and control groups" width="100%">
  <br>
  <img src=".github/assets/shot-home.en.svg" alt="Preview (Russian UI)" width="240">
</p>

<h3><a name="run"></a><img src=".github/assets/h-run.en.svg" alt="Run locally" width="100%"></h3>

If a ZIP is available under [Releases](https://github.com/lepex1/dota2-config-transfer/releases), download and extract it. To build from source, follow the instructions below.

**Transfer settings**

1. Close Dota 2 and wait for syncing to finish. In the game's properties, disable Steam Cloud on both accounts. Choose **Exit** from the Steam menu. Closing the window can leave Steam in the system tray. The app won't write files while Steam or Dota 2 is running.
2. Run `dota2-config-transfer.exe`. If the app can't find Steam, enter the path to the folder containing `userdata` and click **Найти аккаунты** (Find accounts).
3. Use **Между аккаунтами** (Between accounts) and choose a source and destination. Check the numeric IDs, especially if the nicknames are similar.
4. Keep the categories you need and click **Предпросмотр** (Preview). Check the transfer direction and file list. For hero grids, the app checks the JSON format and shows how many grids it found.
5. Click **Перенести** (Transfer) and wait for the backup path to appear. Leave Steam and Dota 2 closed until the transfer finishes.
6. With Steam Cloud still off, check the settings in-game on the destination account. Close the game and save a verified copy of the `570` folder outside Steam before turning sync back on.

<details>
<summary><b>Steam Cloud conflict after a transfer</b></summary>

To keep the settings you verified, upload the local version only if Steam clearly marks it as local. If you're unsure which one to pick, close the dialog without confirming. Check your settings in-game after sync. If the cloud overwrote them, turn off Steam Cloud, quit Steam, and restore the verified files from your separate copy.

</details>

<details>
<summary><b>Restore from a backup</b></summary>

Close the game, turn off Steam Cloud for the destination account, and quit Steam. Select **Из резервной копии** (Restore from backup), then choose the account, date, and categories. **Открыть папку копии** (Open backup folder) opens the selected backup in File Explorer. Review the list in **Предпросмотр** (Preview) before clicking **Восстановить** (Restore).

Backups sit next to `570` under `Steam\userdata\<destination ID>\`. The app backs up the whole `570` folder but restores only the settings in your selected categories. Before restoring, it backs up the current state again.

- New backups (`_backup_570_YYYYMMDD_HHMMSS_mmm_v1`) contain a `.dota2-config-transfer` file with the destination ID and SHA-256 checksums for supported settings. The app checks them at preview and again before writing. If a check fails, choose another backup. Checksums help detect corruption; use only your own trusted backups.
- Restoring from a new backup can delete a file that did not exist when you made the backup. The app asks you to confirm deletions separately. To keep such a file, cancel the preview and deselect its category.
- Older backups without the `_v1` suffix have no checksum verification. The app skips missing files and deletes nothing.

If a write fails, the app tries to undo the changes. If the rollback is incomplete, save the backup path shown in the message and restore the affected categories before launching the game.

</details>

<details>
<summary><b>If hero grids don't appear in-game</b></summary>

Replacing `remote\cfg\hero_grid_config.json` while Steam is open can leave Steam with the old file size. The game may read only part of the JSON and log `Unable to parse hero grid file` in `game\dota\console.log`.

If this happens after a transfer with an older version, don't save a new grid over the file. Close the game, quit Steam, and preview only **Сетка героев** (Hero grids). If the files already match, restart Steam and check **Ваши сетки** (Your grids) with Steam Cloud off. If they differ, check the source and transfer just that category with Steam closed.

</details>

<details>
<summary><b>Privacy</b></summary>

The app needs no Steam sign-in, password, or API key. It reads local `userdata` directories, nicknames from `config\loginusers.vdf`, and avatars from `config\avatarcache`. If you click **Загрузить аватарки** (Load avatars), it requests profiles by SteamID64 from `steamcommunity.com` and downloads missing images from Steam's servers. Settings files and backups stay on your computer.

Before sharing screenshots or bug reports, hide nicknames, IDs, and personal paths. Do not attach `loginusers.vdf` or full backups.

</details>

<details>
<summary><b>Build from source and package the ZIP</b></summary>

You need Windows x64, current stable Rust with the `x86_64-pc-windows-msvc` target, and Visual Studio Build Tools with the C++ components and Windows SDK. Run these commands in PowerShell from the project root:

```powershell
cargo fmt --check
cargo test --release --locked
cargo build --release --locked
```

The executable is `target\release\dota2-config-transfer.exe`. The ZIP includes the [app license](LICENSE) (MIT), the [Material Icons Round license](assets/material-icons/LICENSE) (Apache 2.0), and [license notices for dependencies and embedded fonts](THIRD-PARTY-NOTICES.txt).

Use these flags if you're building a ZIP to distribute. They link the CRT statically and remove absolute paths to the project and Cargo cache from diagnostic messages.

```powershell
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$env:CARGO_ENCODED_RUSTFLAGS = @(
  '-C', 'target-feature=+crt-static',
  "--remap-path-prefix=$PWD=.",
  "--remap-path-prefix=$cargoHome=.cargo"
) -join [char]31
cargo build --release --locked
```

After building, run `.\scripts\package-windows.ps1`. The ZIP and its `.sha256` file go into `target\package`. To check a downloaded ZIP, run `Get-FileHash -Algorithm SHA256 <archive.zip>` with the filename you downloaded, then compare the result with the published checksum.

The standard tests use temporary directories under `tmp`. A separate test checks that running Steam or Dota 2 blocks writes to a test destination:

```powershell
cargo test --release --locked running_client_blocks_real_apply_before_backup -- --ignored
```

</details>

<h3><a name="thanks"></a><img src=".github/assets/h-thanks.en.svg" alt="Thanks" width="100%"></h3>

- [Valve](https://www.valvesoftware.com/) for Dota 2 and Steam.
- [The egui authors](https://github.com/emilk/egui) for the UI library.
- [Google Material Design](https://m3.material.io/) for the color palette and icons.

<h3><a name="license"></a><img src=".github/assets/h-license.en.svg" alt="License" width="100%"></h3>

- App code: [MIT](LICENSE).
- Material Icons Round: [Apache 2.0](assets/material-icons/LICENSE).

Dota 2 and Steam are trademarks of Valve. This project is unaffiliated with Valve.

---

<p align="center">
  Made by <a href="https://github.com/lepex1">lepex1</a>
</p>
