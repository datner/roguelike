---
title: look
type: note
permalink: roguelike/plans/look
status: open
open_slices: 8
---

# Plan: look — an art direction for the Caves in the Stillness, and the engine it needs
Summary: The look is written down and ruled on from mock shots, a phase carries a palette that recolours the whole world, and `gui` runs on Bevy with `bevy_egui`: panels as before, the map drawn by Bevy with smooth flickering light and black dark, and the page given its ornament.
Read first: `docs/roadmap.md` (The look, Decisions, 0.0), `docs/gdd.md` (Look and sound), `docs/bible.md` (Look and sound, The phases, The place), ADR 0020, ADR 0022, ADR 0023, ADR 0027, `gui/CLAUDE.md`, `docs/memory/gui-terminal-look.md`.

## Goal

Today the window is a terminal with a brown pool of light in it: any glyph roguelike. Done, a
shot of the Caves in the Stillness is this game's and no other's: a world nearly without colour,
a held light that moves and is the only warmth, dark that is black, and a page that looks like
an almanac and not a debug panel. The look is a document the owner has ruled on, the palette is
data a phase carries, and the window runs on an engine that `motion` (slides, weather) and
`sound` can build on without building an engine by hand.

## Decisions

**The document comes first and is ruled on.** `docs/look.md` is the art direction: the rules of
the look in general, then the Stillness in the Caves in particular, with mock shots. No slice
after 1 starts before the owner has ruled; the rulings are written into `docs/look.md` (the
rejected variants and their shots deleted) and, where they change a later slice, into this plan.

**A mock shot is a real PNG from a hand-written scene.** A test-only module draws a scene file
(an ASCII map, a legend of glyphs and colours, a light, or a page of text with colour spans)
through the drawing code that exists, with the game's font. Why: an agent can read a PNG and
cannot see a browser page; the owner sees the same pixels the game will make; nothing in `game`
changes to make one. The module is scaffolding and is deleted when the map moves to Bevy
(slice 5); the PNGs stay in `docs/look/`.

**What the mock shots offer.** Three palettes for the same cave room (rock, water, grass, a
chasm, remembered ground, the visitor, two goblins), each at rest and in a fight (an intent's
ochre tint, a struck tile, blood):

- **Ash** (recommended): the world in neutral greys, a tenth of its colour left; the held
  light warm, the only warmth on the screen; blood dull, never bright.
- **Bone**: warm greys, the held light near white.
- **Slate**: cool blue-greys, low contrast, the held light warm.

Then, in the recommended palette unless ruled otherwise: a strip of four frames of the held
light flickering; the whole page (side panel, log, status) with its ornament; the title screen;
the death screen. The bible's rules bind them all: not dressed as evil, people small in a large
dark, the Stillness the clue (nothing in it leans, so nothing in it is tinted by the phase).

**The palette is a grade, not a colour table.** Content keeps its own colours (`Appearance`,
terrain). A phase carries a `Palette` in `data/phases.ron`: how much colour the world keeps
(saturation), the tone what is lost leans to, the colour of light, the colour of dark. `game`'s
render grades every world cell with it; marks that are the game speaking (telegraphs, intents,
cursors) are laid on after the grade and keep their colour. Why: one small record recolours
everything, including content not yet written, and a new phase costs one record and no sweep
over blueprints. This plan fills the Stillness; the other phases get the identity palette
(today's colours) until their editions.

**The palette is look only.** No rule reads it; it is not saved; sight and light strength are
unchanged. `front` grades the item colours it shows in panels with the same function, so the
page and the map agree.

**The engine: `gui` moves to Bevy with `bevy_egui`, in three steps that each leave a working
window** (the roadmap's call; ADR 0020's triggers 1, 3, 5 and 7 are all in `look`, `motion` and
`sound`). First the shell: Bevy hosts the same egui code, the map still painted by egui. Then
the shots, rendered by a headless Bevy app. Then the map, drawn by Bevy under the panels. The
panels, menu, modes and key bindings stay egui code throughout. Effects (`fx.rs`) stay an egui
overlay on the single tile↔pixel mapping; `motion` owns them and moves them.

**`App` stays a plain struct with a `ui(&egui::Context)` function.** Bevy holds it as a
resource and calls it. Why: `egui_kittest` window tests keep driving it without Bevy, and no
flow or drawing rule learns Bevy's ECS. Bevy's ECS is used only for what Bevy draws; the rule
that `gui` never names hecs, `Command` or `Entity` (the game's) stands.

**Versions, checked 2026-11-16:** Bevy 0.20.1; `bevy_egui` 0.43.1, on egui 0.36. `gui` is on
egui 0.37, so the move ports `egui::Panel` and `App::ui` back one version unless a `bevy_egui`
on 0.37 is out when slice 3 starts. Bevy comes in with `default-features = false` and only the
features `gui` uses; no Bevy audio until `sound` decides.

**Light.** `game` still computes it per tile (ADR 0020). `gui` uploads it as a texture, one
texel a tile, sampled smoothly and multiplied over the map in a shader, so falloff ignores tile
edges. Flicker is the frontend's, from its clock and never from `GameState.rngs`: it changes how
light looks, not what is lit. Unlit, unseen ground is black; remembered ground is the palette's
dark tone, glyphs only. The stopped clock gives one fixed flicker frame, so shots stay exact.

**Sprites carry over.** F2 still swaps glyphs for the atlas (ADR 0023); in Bevy it is the same
quad with another texture. A tileset stays the roadmap's 0.3 question.

**The page** follows the ruled mock: ornament from box characters only, one typeface, the
title and death screens given room, words from `docs/words.md` in the voice.

## Slices

### 1. The art direction — open

- Write the scene format and its renderer as a test-only module beside `gui/src/app/shots.rs`
  (`mocks.rs`): a scene is a text file under `docs/look/scenes/` holding an ASCII map, a legend
  (glyph, colour, whether lit), a held light (position, colour, reach) and a palette; or a page
  of text rows with colour spans. Build `Grid<Cell>` and `Grid<Option<Lit>>` from it and draw
  with `map_view::draw`; draw pages with `theme::line` on the text grid.
- Add `scripts/mocks.sh [scene...]`, which renders the scenes to `docs/look/<scene>.png`.
- Write the scenes Decisions lists (What the mock shots offer): the room at rest and in a fight
  in Ash, Bone and Slate; the flicker strip; the page; the title screen; the death screen.
  Take every word on the page, title and death scenes from `docs/words.md` or the bible's
  voice; if a word is new, list it under `Open:`.
- Read each PNG once, cropped to its scene, and fix what reads badly (a glyph lost on its
  ground, a palette that is merely dim, dark that is grey).
- Write `docs/look.md`: the rules of the look (from the GDD's and the bible's Look and sound,
  not restated loosely: one line each and what it forbids), then The Stillness in the Caves
  with each mock shot embedded under a heading the owner can answer by name, each palette's
  numbers, and a closing list "To rule on" (the palette; the held light's colour; the page's
  ornament; the title; the death screen).
- Add `palette` and `mock shot` to `docs/glossary.md`; add `docs/look.md` to `CLAUDE.md`'s
  Layout.

Done when: `scripts/mocks.sh` renders every scene, `docs/look.md` shows them, `scripts/check.sh`
is green, the slice is marked done and committed. Then the main session stops for the owner.

### 2. The palette — open

- Add `Palette` to `game/src/phase.rs` and `data/phases.ron` (Decisions, The palette is a
  grade), with the ruled numbers for the Stillness and the identity for the others; a missing
  field is the identity.
- Add `Palette::grade(Rgb) -> Rgb` and apply it in `game`'s render to every world cell, before
  telegraph, intent and cursor marks are laid on.
- If `front::text` hands panel rows an `Appearance` colour, grade it there too.
- Test in `game`: the identity palette changes no cell; a palette with no saturation makes
  every world cell grey; a telegraphed tile keeps its mark's colour under any palette. Pin no
  number from `data/`.
- Write ADR 0031 (the palette is a grade a phase carries; look only).
- Run `scripts/fixtures.sh` (the data's format changed), then `scripts/shots.sh --update`;
  read `floor` and `intents` cropped to the map and compare with the ruled mock shot.
- Update `docs/gdd.md` (Look and sound) with a `Now:` line.

Done when: the tests pass, `scripts/shots.sh --check` passes on the new references, `floor`
reads as the ruled mock shot does, `scripts/check.sh` is green, the slice is marked done and
committed.

### 3. The shell on Bevy — open

- Write ADR 0032: `gui` on Bevy with `bevy_egui`; what of ADR 0020 it supersedes (eframe, the
  egui-painted map, "no custom shaders") and what stands (keyboard first, effects as frontend
  state, light computed in `game`). Mark 0020 superseded in part in `docs/decisions/README.md`.
- Check crates.io for a `bevy_egui` on egui 0.37. If there is none, set the workspace's egui to
  the version `bevy_egui` uses and port `gui` back to it (`egui::Panel` → `SidePanel` /
  `TopBottomPanel`, `App::ui`'s signature), `egui_kittest` to match.
- Add `bevy` (`default-features = false`; only windowing, 2D rendering, the asset server and
  PNG) and `bevy_egui` to `[workspace.dependencies]`; remove `eframe`.
- Make `main.rs` a Bevy app that holds `App` as a resource and calls its `ui(&egui::Context)`
  each frame in `bevy_egui`'s pass; save through `title::finish` on quit and on window close.
- Keep `App` free of Bevy types (Decisions). Keep the window tests on `egui_kittest`.
- If the dev build takes over two minutes clean, add Bevy's `dynamic_linking` feature for dev
  builds and say so in `gui/CLAUDE.md`. If the build needs a system library, add it to the
  flake's dev shell.
- Update `gui/CLAUDE.md` (the first line, the egui API line, the Bevy check line), root
  `CLAUDE.md` (Conventions: versions) and the two memory notes that name eframe.

Why: after this slice the window is the same picture on a new shell, so the shots still check
it and anything that differs is a porting mistake.

Done when: `cargo build -p gui` builds a Bevy binary, every `gui` test passes,
`scripts/shots.sh --check` passes (or differs only by the egui version's text rendering: name
the largest difference, then `--update`), `scripts/check.sh` is green, the slice is marked done
and committed.

### 4. Shots from Bevy — open

- Build a headless Bevy app (no window; the render target an image) that runs the same systems
  as `main.rs` on a stopped clock (`TimeUpdateStrategy::ManualDuration`), draws one scene and
  writes the target to a PNG.
- Move `shots.rs`'s scenes onto it; keep `scripts/shots.sh`'s interface (`<dir>`, `--check`,
  `--update`, shot names, `--crop`) and the references' place.
- If `bevy_egui` cannot draw into an image target, render the egui pass with `egui_kittest` as
  now and lay it over Bevy's image at the window's size; report which under `Open:`.
- Run `--check` against the references of slice 3 before updating anything.

Why: the next slice moves the map out of egui, where `egui_kittest` cannot see it.

Done when: `scripts/shots.sh --check` passes on references made by the Bevy harness, which
differ from slice 3's by no more than antialiasing (name the largest difference), two runs give
identical PNGs, `scripts/check.sh` is green, the slice is marked done and committed.

### 5. The map in Bevy — open

- Draw the map with Bevy 2D under the egui panels: a camera whose viewport is the map panel's
  rectangle; per tile a background quad and a glyph, from `game::render_layers`' `Grid<Cell>`,
  updated only where a cell changed.
- Keep one tile↔pixel mapping (`map_view::Layout`), shared by Bevy's map, the pointer and the
  egui overlay `fx.rs` draws; the shake moves the camera by the same shift.
- Draw glyphs as `Text2d` in the game's font. If a full map view then costs over 8 ms a frame
  in a release build, bake the font's glyphs into an atlas at start and draw them as sprites.
- Draw `Cell.sprite` from the tiles atlas on the same quad when F2 is on.
- Keep the light as it is drawn today (corner strengths as vertex colours, or one tint a tile
  if a quad cannot take them); slice 6 replaces it.
- Delete `map_view::draw`, `mocks.rs`, `scripts/mocks.sh` and `docs/look/scenes/`; keep the
  PNGs in `docs/look/`.
- Run `scripts/shots.sh --check`; read the diff of `floor`, `aim` and `fx` cropped to the map,
  and update the references when glyphs, cursors, marks and effects sit on the same tiles.

Done when: no egui code paints a tile, the pointer and cursor tests pass, the frame time of a
full map view in a release build is stated in the report and is under 8 ms, the shots are
updated, `scripts/check.sh` is green, the slice is marked done and committed.

### 6. Light — open

- Upload `Grid<Option<Lit>>` each turn as a texture, one texel a tile, linear sampling; draw
  the map through a `Material2d` whose shader multiplies it over tiles and glyphs, coloured by
  the palette's light.
- Make unseen ground black and remembered ground the palette's dark tone, glyphs only.
- Flicker the held light from the frame clock (Decisions, Light): strength and reach moving a
  little, slowly, as the ruled flicker strip shows; one fixed frame on a stopped clock.
- Request a redraw while a light is in view; stop when none is.
  Why: the window idles between inputs today, and a flicker needs frames.
- Add a shot `light`: a strip of four frames, the clock stepped between them.
- Test: the flicker function is the same for the same clock, never reads `GameState`, and
  stays inside the ruled bounds.

Done when: `floor` shows falloff with no tile edges in it and black beyond, `light` matches
the ruled flicker strip, the frame time is still under 8 ms, the shots are updated,
`scripts/check.sh` is green, the slice is marked done and committed.

### 7. The page — open

- Rework `theme::boxed` and the panels to the ruled page mock shot: the ornament, the titles,
  the rules between sections, all from box characters in the one typeface.
- Rebuild the title menu and the death screen to their ruled mock shots, with room around them.
- Take every new word from `docs/look.md`'s ruled page and add it to `docs/words.md` under a
  table for this plan.
- If the In sight box with six wrapped rows and the Look box open overflows the side column,
  cap the rows to what fits and end with "and N more".
  Why: left open by `intents`; the page's new spacing decides the room there is.
- Add a glyph the ornament needs to the font check; if `assets/DejaVuSansMono.ttf` lacks it,
  choose one it has.
- Update every reference the page moves; read `menu`, `death` and `play` cropped.

Done when: the three screens match their ruled mock shots, no text leaves its box in any shot,
`scripts/check.sh` is green, the slice is marked done and committed.

### 8. Proof — open

- Read the whole `floor` and `intents` shots once and compare with `docs/look.md`; list what
  departs from it under `Open:`.
- Put the built shots in `docs/look.md` beside the mock shots they came from.
- Update `README.md` (Structure, how to build and run on Bevy), `docs/gdd.md` (Look and sound:
  `Now:`), `docs/roadmap.md` (mark `look` built, The engine decision as taken, Next) and the
  memory note [[Suggest bevy_egui move]] (the move is made; what the note now watches).
- Run `scripts/plans.sh --sync`.

Done when: `scripts/shots.sh --check` and `scripts/check.sh` are green, the docs above are
updated, the slice is marked done and committed.

## Out of scope

- Motion of any kind but the light's flicker: slides, leans, recoil, the held frame, deaths,
  water and grass moving, weather, particles. That is `motion`, which also moves `fx.rs` to Bevy.
- Sound, and choosing an audio crate (`sound`).
- Palettes for the Embers, the Rime, the Tempest and the Mire; the Castle's look.
- Light from anything but the held light, and light as a rule (the GDD's Darkness).
- The Stillness's wrong detail (bible, Look and sound): content, for the owner.
- A tileset or new sprite art; a CRT look, bloom or any post-process.
- A web build.

## Connections

Exempt: a frontend plan; the palette is look only and no rule reads it.

## Relations

- part_of [[Plans]]
- builds_on [[roadmap]]
- builds_on [[gdd]]
- builds_on [[bible]]
- builds_on [[0020-windowed-frontend-egui]]
- builds_on [[0022-effects-stream]]
- builds_on [[0023-sprites]]
- builds_on [[0027-phases]]
- relates_to [[gui]]
- relates_to [[intents]]
- relates_to [[phases]]
- relates_to [[GUI terminal look]]
- relates_to [[Suggest bevy_egui move]]
