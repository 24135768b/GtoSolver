# GTO Solver

A free, open-source GTO solver for Texas hold'em postflop spots, packaged as a
desktop app (Tauri + Vue 3 + Rust).

This is a fork of [Desktop Postflop] by Wataru Inariba. The upstream
[postflop-solver] engine is vendored in `engine/` so it can be changed along
with the app. The upstream projects stopped development in October 2023.

[Desktop Postflop]: https://github.com/b-inary/desktop-postflop
[postflop-solver]: https://github.com/b-inary/postflop-solver

## Differences from upstream

- **Vendored engine.** `engine/` is a local copy of `postflop-solver`,
  referenced by path from `src-tauri/Cargo.toml`.
- **Builds on stable Rust.** The nightly-only `custom-alloc` feature is off.
  Memory compression still works, because it is a runtime option.
- **Modern rustc fix.** `engine/src/action_tree.rs` is patched for the
  `dangerous_implicit_autorefs` lint, which is deny-by-default since rustc 1.91.
- **Preflop range library.** A "Preflop Ranges" page in the sidebar lets you
  browse 6-max, 9-max, heads-up and MTT preflop ranges and copy a spot straight
  into the OOP or IP range editor.

## Requirements

- Windows 10/11, macOS 11.7+, or Linux with glibc 2.31+
- x86-64 CPU with AVX2 (Intel Haswell / AMD Zen or newer), or Apple silicon.
  Without AVX2, remove the flag in `src-tauri/.cargo/config.toml` and rebuild.

## Build

Install [Rust] (stable) and [Node.js] 20+. On Linux, also install the
[Tauri prerequisites]. Then:

```sh
npm install
npm run tauri dev      # run the app with hot reload
npm run tauri build    # release build
```

The installer and executable end up in `src-tauri/target/release/bundle/`.

[Rust]: https://www.rust-lang.org/learn/get-started
[Node.js]: https://nodejs.org/en/
[Tauri prerequisites]: https://tauri.app/v1/guides/getting-started/prerequisites/

## Development

See [DEVELOP.md](DEVELOP.md) for the architecture, the solve flow, the
directory map, and how to add a new backend command.

## Uninstall

On Windows, after uninstalling, delete this folder to remove saved data:

```
C:\Users\<username>\AppData\Local\local.gto-solver
```

## License

Copyright (C) 2022 Wataru Inariba (original Desktop Postflop and
postflop-solver). Modifications are by the contributors to this fork.

This program is free software: you can redistribute it and/or modify it under
the terms of the GNU Affero General Public License as published by the Free
Software Foundation, either version 3 of the License, or (at your option) any
later version.

This program is distributed in the hope that it will be useful, but WITHOUT ANY
WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A
PARTICULAR PURPOSE. See the GNU Affero General Public License for more details.

You should have received a copy of the GNU Affero General Public License along
with this program. If not, see <https://www.gnu.org/licenses/>.
