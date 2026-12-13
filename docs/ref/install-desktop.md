# Local desktop install

Owner-local arm64 `.app` → `/Applications`, signed as `Aki Dev Sync Dev` so TCC grants survive rebuilds. Not a release, not a DMG, no sudo.

```sh
npm run build:app             # = ./scripts/install-desktop.sh
FORCE=1 npm run build:app     # build even when the built .app is current
npm run build:rmaa            # the .app only: nothing signed, nothing installed, the running app untouched
```

`build:app` runs four steps: create or reuse the `Aki Dev Sync Dev` identity in the login keychain, build the arm64 `.app` (`NO_REVEAL=1 npm run build:rmaa`, so Finder does not pop up), sign it with that identity keeping its entitlements, then quit the running app and replace `/Applications/Aki Dev Sync.app`. An app that was running is reopened on the new build, without npm's build environment (`npm_*`, `INIT_CWD`, `NODE`), which `open` would otherwise hand to the app and every shell it starts. If the destination is root-owned, it prints the one-time `chown` command and exits.

The build step is skipped, and the run only signs and installs, when the built `.app` is current: its version equals `package.json` and its `Contents/Info.plist` is newer than every git-tracked or untracked-not-ignored file in the list `SOURCES` in `scripts/install-desktop.sh`: `src/`, `src-tauri/`, `public/`, `share/` (Markdown excluded under `src/` and `src-tauri/`), `index.html`, `vite.config.js`, `package.json`, `package-lock.json`, `CHANGELOG.md` (the in-app changelog), the build wrappers `scripts/tauri-runner.js` and `scripts/sync-version.js`, and the three `scripts/*.sh` the Rust crate embeds. Signing and `xattr -cr` do not touch `Info.plist`, so its time is the time of the last build. The script prints the reason it builds (`src/App.vue changed after the last build`) or that it skipped. A source file deleted without any other change is not detected; `FORCE=1` covers that.

**It quits the running app**, and every in-app terminal with it. Started from one of those terminals or from the BUILD button, the script ignores the hang-up and still finishes the swap.

The bundle id is written in one place, `src-tauri/tauri.conf.json` (`aki.devsync`): `codesign` reads it from the built app's `Info.plist`, and no script repeats it.

Apple/TCC mechanism: `~/.aki/akidevrule/docs/ref/fact-macos-codesign-tcc.md`. Aki install pattern: `/Volumes/DEV/Frameworks/Tauri/AkiTauri/ref/install-desktop.md`.

## DMG to hand to a person

```sh
npm run build:rmad:friend   # arm64
npm run build:rmud:friend   # universal (Intel + Apple Silicon)
```

Output: `src-tauri/target/{aarch64|universal}-apple-darwin/release/bundle/dmg/Aki-DevSync-Installer-v{version}.{HHMM}-{arm|uni}.dmg`. It is the DMG Tauri builds, with its background and window, plus two files from `scripts/installer/`: `RUN BETA.command` and `README.png` (a five-step picture guide, rendered from `dev/html-render/installer-readme.html`) on the top plate of the background, marked as the recommended way, above the app and Applications on the second plate. The background is rendered from `dev/html-render/dmg-bg.html` (command in its first line) for the icon positions in `src-tauri/tauri.conf.json` and `scripts/post-build.js`: move an icon and that page changes with it. Finder draws icon labels in dark text, so each icon sits on a light plate.

`scripts/post-build.js` renames every DMG and calls `scripts/inject-dmg-file.js`; `FRIEND=1` (set by both scripts) only adds `-Installer-` to the name. The inject step copies the two files in and writes all four icon positions straight into the volume's `.DS_Store`, without Finder: Finder saves a position a script sets only when it chooses to, so a scripted placement could leave the two files off screen. No Finder window opens during the build: see [DMG window layout](#dmg-window-layout).

The recipient double-clicks `RUN BETA`: it creates the `Aki Dev Sync Dev` identity on their Mac, signs the app, installs it to `/Applications` (or `~/Applications` when `/Applications` is not writable and the app is not already there) and launches it, so the grants they give the app survive the next DMG they receive. It uses only tools that ship with macOS, so Xcode and the Command Line Tools are not needed. On an Intel Mac the arm64 DMG stops with a message asking for the universal build. Every failure names its cause and keeps the Terminal window open until a key is pressed; after install it checks that the copy carries the identity and no quarantine flag. `README.png` shows the five steps, including the Open Anyway path for the macOS block on first open.

Not a release artifact: the GitHub Release carries the `build:rmud` `.dmg`. In this app that release DMG carries the same RUN BETA and README.png (it replaced an ad-hoc helper whose signature changed on every update, so folder grants were lost each time); `FRIEND=1` only changes the name.

## DMG window layout

Every DMG build (`build:rmad`, `build:rmud`, both `:friend`) runs without Finder. Tauri lays the DMG window out (size, background, icon size) with a Finder script, which opens a window that can take the keyboard and that a stray click can change. `scripts/tauri-runner.js` sets `CI=true`, Tauri's only switch for skipping that script, whenever `scripts/installer/dmg-layout-<key>.DS_Store` exists, and the inject step copies that file into the volume before it writes the icon positions.

`<key>` is a hash of `productName` and `bundle.macOS.dmg` in `src-tauri/tauri.conf.json`. After a change to either, no saved file matches: that one build lets Tauri run Finder (the runner prints a line saying so; leave the window alone until it closes), and the inject step saves the result under the new key and deletes the old file. Commit the new file with the settings change. A new background picture under the same file name needs no new layout.
