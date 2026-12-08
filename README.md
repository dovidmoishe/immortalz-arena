# Ember Rift

**A 1v1 sky-arena fighter by Immortalz Gaming.** Two fighters, one floating island, no way down
except over the edge. Knock your rival off the rim, or empty their health, twice. The more damage
they've taken, the further every hit throws them.

Built on the studio's stack (Rust, Bevy 0.20.1, avian3d 0.8, the same as Ravaging Legacy). It runs
natively with `cargo run` and in the browser through `wasm32-unknown-unknown` + `wasm-bindgen`.
It is the showcase game for the Hiosis demo: it reports each bout's result to a host page (see
[Hosting](#hosting-the-hiosis-contract)).

![Title](review/title.png)

## The fight

- **2 stocks each.** You lose a stock on a **ring-out** (knocked over the rim) or when your **health
  hits zero** (a K.O.). Health resets with each stock. The bout ends when one side has no stocks
  left. If both lose their last stock on the same tick, it's a **draw**.
- **Knockback grows with damage.** A full-health fighter barely slides. A battered one flies.
- **Hit-stop** on every hit (longest on heavies), **camera shake**, sparks and shock rings, and
  **slow motion on the final blow**.
- **Round clock: 99 s.** At time-out the side with more stocks wins, and the trailing side's
  stocks are reported as 0. If stocks are level, it's **sudden death**: one stock each at 1 HP.
- **Moves:** a three-hit light string (jab, cross, hook), a heavy roundhouse (slow, big knockback;
  the string can cancel into it from the second hit), a guard that blocks hits from the front
  (it chips a little), and a dodge (a quick step with invulnerability frames).

## Controls

| | Player 1 | Player 2 |
|---|---|---|
| Move | W A S D | Arrow keys |
| Light attack (tap again to chain) | F | K |
| Heavy attack | G | L |
| Block (hold) | H | ; |
| Dodge | hold block + tap a direction | hold block + tap a direction |

**Gamepads** (gilrs natively, the Gamepad API in the browser): left stick or d-pad to move,
A/✕ or X/□ for light, Y/△ for heavy, any shoulder button or trigger to block, B/○ to dodge,
Start/A to confirm. The first pad plays the first human side, the second pad the other.

**One player vs the CPU:** with only one human side, *both* key sets control that fighter.
Menus: ↑/↓ and Enter (or 1 and 2) on the title. Enter/Start rematches after a bout, Esc returns to
the title.

## Run it

Natively:

```sh
cargo run --release                         # title menu: 1P vs CPU or 2P
cargo run --release -- --demo               # the fixed-seed CPU vs CPU demo
cargo run --release -- --p1 Nova --p2 Zenith --cpu 2 --seed 9
cargo run --release -- --hosted             # waits; press Enter to stand in for arena.start()
```

Browser (one command builds, one serves):

```sh
./tools/build_web.sh        # cargo build --target wasm32-unknown-unknown, wasm-bindgen, copy assets
python3 play.py             # serves web/ at http://127.0.0.1:8090/ and opens it
python3 play.py --demo      # opens ?demo=1
```

`web/` is the complete static package: `index.html`, `pkg/` (wasm + JS) and `assets/`. Copy it
anywhere and serve it statically. Serve the `.wasm` with gzip (or Brotli) compression, because it's
35 MB raw and about 10 MB compressed. `build_web.sh` also writes `pkg/ember_rift_bg.wasm.gz`, and
`play.py` serves that copy. Requirements: the `wasm32-unknown-unknown` rustup target and
`wasm-bindgen-cli` 0.2.130 (it must match `Cargo.lock`). Install
[binaryen](https://github.com/WebAssembly/binaryen) and the script runs `wasm-opt` too.

URL parameters:

| Param | Meaning |
|---|---|
| `p1`, `p2` | Display names (fighter or team names), up to 18 characters |
| `cpu=1` / `cpu=2` | Which side the CPU plays (`cpu=3`: both). Skips the title menu |
| `seed=N` | Seed for the CPU's choices |
| `hosted=1` | Waits on a calm "Waiting for the match to start" screen until the host calls `window.arena.start()` |
| `demo=1` | CPU vs CPU on a fixed seed: the same bout every time, about 45 s, ending 1 stock to 0 |

## Hosting: the Hiosis contract

The page defines `window.arena` before the game loads:

```js
window.arena.start();   // begin the bout (hosted mode). Also starts a rematch after a finish.
window.arena.state();   // { phase: "waiting"|"countdown"|"fight"|"finished",
                        //   stocks: [p1, p2], health: [p1, p2] (0-100),
                        //   winner: null | "first" | "second" | "draw" }
```

When a bout ends, exactly once per bout, the game:

```js
window.dispatchEvent(new CustomEvent("arena:finish", { detail: { outcome, stocks } }));
window.parent.postMessage({ type: "arena:finish", outcome, stocks }, "*");   // only when embedded
```

`outcome` is `"first" | "second" | "draw"`. `stocks` is `[p1Remaining, p2Remaining]`: integers
0–2, at least one is 0, and they always match the outcome. The finish fires on the tick of the
final blow. `state().phase` turns to `"finished"` on the same frame, and the result screen follows
about 3 s later, after the slow-motion replay. A unit test runs 200 CPU bouts and checks every finish
against this rule (`cargo test --release`).

Embedding tips: give the iframe `allow="gamepad; autoplay"`. Browsers keep audio muted until the
page gets a click or a key press. The HUD is drawn inside the canvas and scales with its height,
and nothing in the browser chrome overlaps the action, so a 16:9 screen share reads cleanly at 720p.

### Determinism

The whole fight (`src/sim.rs`) is a pure simulation stepped at a fixed 60 Hz in `FixedUpdate`.
The CPU draws its choices from the bout's own xorshift generator, and the simulation never reads
the clock. It uses only `+ - * /` and `sqrt`, so native and wasm compute identical numbers.
Rendering, animation, slow motion and effects only read the simulation. That's why `?demo=1`
plays the same fight every time: the demo seed (284) is checked by
`demo_seed_is_decisive_and_short` (1–0, 30–60 s). `cargo test --release -- --ignored --nocapture
survey` lists other seeds if you want a different demo.

## Measured (2026-12-08, Apple M4 Pro, Chrome, 1920×1080)

Headless Chrome (system Chrome through Playwright, Metal ANGLE), `node tools/browser-check/check.cjs all`:

- **60 fps** throughout the demo bout: 60.2, 60.0 and 60.2 fps over three 5 s windows, worst frame 18–19 ms.
  Keyboard play: 60.1 fps.
- **Memory:** JS heap 8 MB; the test Chrome's processes total about **1.1 GB RSS** (GPU
  process included).
- **No console errors or page errors** on the title, hosted, keyboard-play and demo runs.
- Download: wasm 35 MB (10 MB gzipped) plus 20 MB of assets (fighters 10 MB, island 2.5 MB, clips
  2.3 MB, audio 1.3 MB). With the gzipped wasm served locally, the demo reached its countdown within
  a few seconds.

Review media in `review/`: `title.png`, `hosted-waiting.png`, `hosted-fight.png`, `play-keyboard.png`,
`demo-result.png`, the `?demo=1` frame sequence `demo-frames/` (one every ~0.4 s) and
`demo-recording.mp4` (Playwright's 1280×720 screen recording of the demo, which is lower frame-rate
than the game itself).

## Art pipeline and Meshy credit log

Following Ravaging Legacy's `AGENTS.md` §3:

- **Fighters:** two approved, already-generated Ravaging Legacy characters, **Lena** (scarlet)
  and the **Noctaran infantry** (white and cyan, called *Vanguard* here). Their old rigging tasks had
  expired from the API, so each prepared mesh was unskinned in Blender and **re-rigged with Meshy**
  (24-bone humanoid). The fighting clips were then **bought on each fighter's own rig**, so no clip
  plays on a body it wasn't made for, and nothing needed retargeting.
  Clips (Meshy library action ids): Boxing Guard (210, looped into the guard idle), Left Jab (191),
  Right Jab (192), Left Hook (193), Roundhouse Kick (207), Block1 (138), Stand Dodge (156), Face
  Punch Reaction (174), Hit Reaction (178), Knock Down (187), Stand Up 8 (351), BeHit FlyUp (7),
  Victory (412), Walk Fight Forward/Back (21/20), Boxing Practice (87, the title and intro idle).
  The game seeks each clip to the frame that the simulation's state requires, so strikes land on
  their active frames, and hit-stop and slow motion freeze or slow the bodies exactly.
- **Arena:** the floating island is a **Meshy text-to-3D** model (smart topology, 20k faces, then a PBR
  texture refine), resized to 1K maps. Everything else is procedural: the vertex-coloured dusk sky,
  noise clouds, embers, the glowing rim that pulses when someone is near the edge, sparks, rings and
  light pillars, plus avian3d rock debris on ring-outs.
- Rebuild the fighters' game files: `tools/build_fighters.sh`. It needs the Meshy outputs in the
  git-ignored `art/rig/` and Pillow, for example `python3 -m venv ~/.local/arena-venv &&
  ~/.local/arena-venv/bin/pip install pillow numpy`. The GLB tools in `tools/` come from Ravaging Legacy.

| Date | Item | Task | Credits |
|---|---|---|---|
| 2026-12-08 | Balance before any spend | n/a | **1,890** |
| 2026-12-08 | Rig Lena (1.72 m) | `01a254f3-73ca-761a-9dbe-d3cd8ed5628d` | 5 |
| 2026-12-08 | Rig Noctaran infantry (1.86 m); a first submit timed out before creating a task, so nothing was charged | `01a254f5-0e4b-7456-8bea-2ac4df45b8bf` | 5 |
| 2026-12-08 | 10 clips on Lena (210,191,192,193,207,138,156,174,178,187) | `01a254f5-aa7c-7155-b0bc-5467db7f8da1` | 30 |
| 2026-12-08 | 6 clips on Lena (351,7,412,21,20,87) | `01a254f5-b005-7507-9dd5-b8245a87bb26` | 18 |
| 2026-12-08 | The same 10 clips on the infantry | `01a254fa-f339-7251-a783-1503c84a6276` | 30 |
| 2026-12-08 | The same 6 clips on the infantry | `01a254fb-09b5-705f-ab6f-874a3b86f4df` | 18 |
| 2026-12-08 | Island, text-to-3D preview (smart topology) | `01a254f6-3a17-757c-ae33-2b602269303c` | 20 |
| 2026-12-08 | Island, texture refine (2K PBR) | `01a254fc-53c6-7203-a63b-6898d42f1210` | 10 |
| 2026-12-08 | **Balance after** (read with `meshy balance`) | n/a | **1,769** |

**Spent: 121 credits by the balance (1,890 → 1,769), within the 300 budget.** The list prices add up
to 136. The account was charged 15 fewer, so the balance figure is the authoritative one.

## Credits

- **Characters:** Lena and the Noctaran infantry from *Ravaging Legacy* (Immortalz Gaming), generated
  with Meshy AI. Fighting animations from Meshy's animation library. Arena island generated with
  Meshy AI for this game.
- **Sound effects and announcer:** generated for this game with ElevenLabs (sound generation and
  text-to-speech, using the "Adam" premade voice). The countdown tick is a synthesized tone.
- **Typeface:** Oxanium by Severin Meyer, SIL Open Font License 1.1 (`assets/fonts/`).
- Engine: Bevy 0.20 and avian3d 0.8, both MIT/Apache-2.0.

## Project map

```
src/sim.rs        the fight: deterministic 60 Hz simulation, the CPU, contract tests
src/flow.rs       stages (title/waiting/intro/countdown/fight/finished), fixed step, slow motion
src/input.rs      keyboard + gamepads into per-side controls
src/fighters.rs   rigged fighters, clip timing from the simulation, hip pinning
src/arena.rs      island, sky, clouds, embers, lights, rim glow
src/camera.rs     framing, intro sweep, finish close-up, shake, bloom/tonemapping/fog
src/vfx.rs        sparks, rings, pillars, debris, screen flash
src/hud.rs        HUD, callouts, title, waiting and result screens
src/audio.rs      SFX and announcer cues
src/web.rs        window.arena bridge and arena:finish
src/config.rs     URL params / CLI flags
web/index.html    page, window.arena, loading screen
tools/            build_web.sh, build_fighters.sh, browser-check/check.cjs, GLB helpers
```

## Known gaps

- Gamepads are wired for both gilrs and the browser, but no physical pad was available, so they
  are untested on hardware.
- FPS and memory were measured in headless Chrome (GPU-accelerated through Metal). A visible
  Chrome window should behave the same but wasn't measured separately.
- Two fighters, a fixed side each (Lena is always P1, Vanguard is always P2). There's no character
  select.
- No music, only ambience, SFX and the announcer.
- Hips are pinned in place, so lying-down clips stay centred on the fighter's position.
