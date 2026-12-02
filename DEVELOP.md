# GTO Solver — developer guide

An open-source postflop GTO solver (desktop app). This is a clean, buildable
fork of [`b-inary/desktop-postflop`](https://github.com/b-inary/desktop-postflop)
with the [`postflop-solver`](https://github.com/b-inary/postflop-solver) engine
**vendored locally** (`engine/`) so we can modify the engine too. The free
"GTO Nexus" app is built on the same upstream codebase; this fork is meant to
be extended in the open.

License: **AGPL-3.0-or-later** (inherited from both upstream projects). If you
distribute builds, you must offer the source under the same license.

---

## 1. Architecture at a glance

```
 Vue 3 + TypeScript (src/)                Rust (src-tauri/)                 Engine (engine/)
 ────────────────────────                 ─────────────────                ────────────────
 components/*.vue  ──calls──▶ invokes.ts ──Tauri IPC──▶ main.rs (registers  ──▶ postflop_solver
 store.ts (Pinia state)       (typed wrappers)          #[tauri::command]s)      ::{game, solver,
 result-types.ts (types)                                solver.rs / tree.rs      action_tree, range,
                                                        range.rs / bunching.rs    bunching, ...}
```

- **Frontend** is a normal Vite + Vue 3 + TypeScript + Tailwind app. The browser
  (WebView2 on Windows) renders it; it holds **no poker logic** — every compute
  call goes to Rust over Tauri IPC.
- **`src/invokes.ts`** is the single bridge file: one typed `async` function per
  backend command (e.g. `treeNew`, `gameInit`, `gameSolveStep`). The UI only ever
  calls these, never `invoke()` directly.
- **`src-tauri/src/main.rs`** registers every command in `invoke_handler`.
  Implementations live in `solver.rs` (game lifecycle + solve), `tree.rs` (action
  tree), `range.rs` (hand ranges), `bunching.rs` (bunching effect).
- **`engine/`** is the actual solver (CFR). The Rust backend holds a global
  `Game` and drives it; the engine does the math.

### The solve flow (what "Build Tree" + "Run Solver" actually do)
1. `rangeFromString` / `rangeUpdate` — set OOP/IP ranges.
2. `treeNew` + board/bet config — build the action tree (`TreeConfig`).
3. `gameInit` — construct the `Game` from ranges + tree + board.
4. `gameMemoryUsage` — returns `[uncompressed_bytes, compressed_bytes]`.
   The UI compares this to available RAM. (In GTO Nexus this is the
   "Exceeds Available RAM" gate.)
5. `gameAllocateMemory(enableCompression)` — allocate the tree.
   `enableCompression=true` stores values as i16 instead of f32 (~half the RAM).
6. loop `gameSolveStep(i)` for N iterations, polling `gameExploitability()`.
7. `gameFinalize`, then `gameGetResults` / `gameGetChanceReports` for the UI.

---

## 2. Directory map

| Path | What it is |
|---|---|
| `src/` | Vue frontend (TypeScript) |
| `src/components/` | UI: `RangeEditor`, `TreeConfig`, `TreeEditor`, `RunSolver`, `Result*`, `BoardSelector`, `BunchingEffect`, `NavBar`, `SideBar` |
| `src/invokes.ts` | Typed wrappers for every Rust command — **the API surface** |
| `src/store.ts` | Pinia store (shared UI state) |
| `src/result-types.ts` | TS types mirroring Rust result structs |
| `src/db.ts` | IndexedDB (Dexie) — saved configs/results |
| `src-tauri/src/` | Rust backend: `main.rs`, `solver.rs`, `tree.rs`, `range.rs`, `bunching.rs` |
| `src-tauri/Cargo.toml` | Rust deps; engine pulled via `path = "../engine"` |
| `src-tauri/tauri.conf.json` | App identity, window, allowlist, CSP |
| `engine/` | Vendored `postflop-solver` crate (CFR solver) |

---

## 3. Build & run

Prereqs (already present on this machine): Rust (stable) + cargo, Node 20+,
WebView2 (ships with Windows 11).

```powershell
# from D:\poker\GtoSolver
npm install            # once (frontend deps + local Tauri CLI)
npm run tauri dev      # hot-reload dev app (Vite + cargo run)
npm run tauri build    # production .exe + installer in src-tauri\target\release
```

`npm run dev` alone runs just the Vite frontend in a browser, but backend
commands will fail there — use `tauri dev` for the real app.

---

## 4. Toolchain note: stable, not nightly

Upstream enables the engine's `custom-alloc` cargo feature, which needs
**nightly Rust** (`#![feature(allocator_api)]`). We **dropped that feature**
(`src-tauri/Cargo.toml`: `postflop-solver = { path = "../engine" }`) so the
project builds on **stable**.

What we lose: a custom bump-allocator micro-optimization during solving.
What we keep: everything else, including **memory compression** — that is a
*runtime* option (`gameAllocateMemory(enableCompression=true)`), not the cargo
feature. To re-enable the nightly allocator later: add back
`features = ["custom-alloc"]` and install nightly.

Dependency pin: the engine needs `bincode 2.0.0-rc.3` exactly (2.0.x released an
API-incompatible version). `src-tauri/Cargo.lock` pins it — don't `cargo update`
bincode without checking it still compiles.

Engine patch for modern rustc: the 2023 engine tripped `dangerous_implicit_autorefs`
(deny-by-default since rustc 1.91) in `engine/src/action_tree.rs` — three tree-walk
lines took an implicit `&` off a raw-pointer deref (`(*node).children[i].lock()`).
Fixed by making the borrow explicit (`(&(*node).children)[i].lock()`), which is
semantically identical. The 6 remaining warnings are a cosmetic lifetime-syntax
lint and are harmless.

---

## 5. How to add a feature (the pattern)

Every backend capability is the same four-step loop. Example — add a command that
returns the current number of tree nodes:

**1. Rust: write the command** (`src-tauri/src/solver.rs` or a module):
```rust
#[tauri::command]
pub fn game_node_count() -> u64 {
    GAME.lock().unwrap().node_count() as u64   // call into the engine
}
```

**2. Rust: register it** (`src-tauri/src/main.rs`, inside `generate_handler![...]`):
```rust
game_node_count,
```

**3. TypeScript: wrap it** (`src/invokes.ts`):
```ts
export const gameNodeCount = async (): Promise<number> =>
  await invoke("game_node_count");
```

**4. Vue: use it** (any component):
```ts
import { gameNodeCount } from "../invokes";
const n = await gameNodeCount();
```

Rules of thumb:
- Poker/compute logic goes in **Rust/engine**, never in Vue.
- Long-running work (solving) is already chunked (`game_solve_step(i)`) so the UI
  can show progress and stay responsive — follow that pattern for anything slow.
- New engine capability → add it in `engine/src/`, expose a `pub fn`, then do the
  four steps above.

---

## 6. Relationship to GTO Nexus

GTO Nexus is a free app built on the same upstream codebase, with extra
features such as account sign-in (Clerk), telemetry, an AI "coach" and a
"trainer" mode. None of those are in this repo. Local notes and the GTO Nexus
frontend files kept in `D:\poker\ReverseNexus` (not part of this repo) are
used **only as a visual/UX reference** if we later want to restyle this app
toward the GTO Nexus look.

## 7. Feature: Preflop range library (sidebar → "Preflop Ranges")

Loads GTO Nexus's default 6-max (and 9-max / HU / MTT) preflop ranges and copies
any spot straight into the OOP or IP range editor.

Pipeline:
- **Data**: `tools/convert_preflop_ranges.mjs` reads GTO Nexus's
  `preflop_ranges_viewer/` folder and emits `public/preflop_ranges.json`
  (fetched at runtime; also copied into `dist/` on build). Regenerate with:
  `node tools/convert_preflop_ranges.mjs ["<path to preflop_ranges_viewer>"]`.
  Each spot stores per hand `[raise, call, allin, range]` (strategy % + arriving
  weight); `fold` is implied.
- **Logic**: `src/preflop.ts` — `handWeight()` computes a hand's range weight as
  `range × (chosen action %) / 100`; `buildRangeString()` turns a spot into an
  engine range string ("AA,AKs:0.5,…").
- **UI**: `src/components/PreflopRanges.vue` — game/stack/position/spot selectors,
  a 13×13 preview (red = raise/all-in, green = call, fill height = weight), an
  action selector (In range / Call only / Raise+All-in), and Copy to OOP / IP.
- **Copy** reuses the existing backend: `rangeFromString(player, str)` then
  `rangeGetWeights` to repaint the grid. No new Rust. `RangeEditor.vue` has a
  watcher so the OOP/IP text box refreshes when a range is copied in.

Why the weight formula: GTO Nexus's `Range` field is the probability the hand
*arrives* at the node (e.g. a hand that's 100% fold but always opened has
Range=1), while raise/call/allin are the conditional strategy — so the usable
range weight multiplies the two. See the memory note `gto-nexus-preflop-ranges`.

More ideas to build next: better save/load, a trainer mode, nicer result
visualizations, batch/scripted solves, restyle toward the GTO Nexus look.

## 8. Feature: Turn / river aggregate reports (sidebar → "Turn Report", "River Report")

For a flop (turn report) or flop + turn (river report), the OOP/IP ranges from
the range editors, and one bet + one raise size, solves a separate game for
every next card and tabulates the strategy frequencies per card. The ranges are
taken as the ranges entering that street.

- **Backend**: `src-tauri/src/aggregate.rs` — `aggregate_solve_street(board,
  card, …)` solves one card in its **own** `PostFlopGame` (the main solve in
  Tauri state is never touched). A 3-card board starts the game on the turn
  (`BoardState::Turn`); a 4-card board starts it on the river
  (`BoardState::River`). The given sizes apply to both players on every
  remaining street (no auto all-in). It returns street-root equity/EV and the
  strategy summary at four fixed decisions: OOP first action, IP vs check,
  IP vs bet, OOP vs check → IP bet. Frequencies are hand strategies weighted by
  normalized reach (same weighting as the per-card chance reports). The core is
  `solve_street_report()` so it is unit-testable without Tauri; run
  `cargo test --release --manifest-path src-tauri/Cargo.toml aggregate`.
- **UI**: `src/components/StreetReport.vue`, used twice in `App.vue` with
  `street="turn"` / `street="river"` — inputs (board follows the Board page
  until edited), a per-card loop calling the command (progress + Stop between
  cards), a decision selector, sorting, an equal-weight Average row, and CSV
  export. Action colors come from `actionColor()` in `src/utils.ts`, shared with
  the result page.
- Speed: ~0.2 s per turn for wide ranges with one size each at 0.5% target, so
  a full 49-card turn report takes ~10 s. River games are much smaller, so a
  48-card river report is faster.
