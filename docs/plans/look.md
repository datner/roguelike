---
title: look
permalink: roguelike/plans/look
type: plan
status: done
open_slices: 0
---

# Plan: look — an art direction for the Caves in the Stillness, built on eframe
Summary: The look is written down and ruled on from mock shots, a phase carries a palette that recolours the whole world, the held light falls off smoothly, flickers and leaves the dark black, and the page has its ornament, all drawn with egui's `Painter`.
Read first: `docs/roadmap.md` (The look, Decisions, 0.0), `docs/gdd.md` (Look and sound), `docs/bible.md` (Look and sound, The phases, The place), ADR 0020, ADR 0022, ADR 0023, ADR 0027, ADR 0031, `gui/CLAUDE.md`, `docs/memory/gui-terminal-look.md`.

## Goal

Today the window is a terminal with a brown pool of light in it: any glyph roguelike. Done, a
shot of the Caves in the Stillness is this game's and no other's: a world nearly without colour,
a held light that moves and is the only warmth, dark that is black, and a page that looks like
an almanac and not a debug panel. The look is a document the owner has ruled on, and the palette
is data a phase carries.

## Decisions

- [decision] **No engine move.** `gui` stays on eframe/egui and everything here is drawn with the `Painter` (ADR 0031, the owner's call on 2026-11-16). What that gives up (bloom, haze, a curved screen) the Stillness does not ask for.

- [decision] **The document comes first and is ruled on.** `docs/look.md` is the art direction: the rules of the look in general, then the Stillness in the Caves in particular, with mock shots. No slice after 1 starts before the owner has ruled; the rulings are written into `docs/look.md` (the rejected variants and their shots deleted) and, where they change a later slice, into this plan.

- [decision] **A mock shot is a real PNG from a hand-written scene.** A test-only module draws a scene file (an ASCII map, a legend of glyphs and colours, a light, or a page of text with colour spans) through the drawing code that exists, with the game's font.
- [why] A mock shot is a real PNG because an agent can read a PNG and cannot see a browser page; the owner sees the same pixels the game will make; nothing in `game` changes to make one. The module and its script stay: the next phase's palette is ruled on the same way.

**What the mock shots offer.** Three palettes for the same cave room (rock, water, grass, a chasm, remembered ground, the visitor, two goblins), each at rest and in a fight (an intent's ochre tint, a struck tile, blood):

- [decision] **Ash** (recommended): the world in neutral greys, a tenth of its colour left; the held light warm, the only warmth on the screen; blood dull, never bright.
- [decision] **Bone**: warm greys, the held light near white.
- [decision] **Slate**: cool blue-greys, low contrast, the held light warm.

- [decision] Then, in the recommended palette unless ruled otherwise: a strip of four frames of the held light flickering; the whole page (side panel, log, status) with its ornament; the title screen; the death screen. The bible's rules bind them all: not dressed as evil, people small in a large dark, the Stillness the clue (nothing in it leans, so nothing in it is tinted by the phase).

- [decision] **The palette is a grade, not a colour table.** Content keeps its own colours (`Appearance`, terrain). A phase carries a `Palette` in `data/phases.ron`: how much colour the world keeps (saturation), the tone what is lost leans to, the colour of light, the colour of dark. `game`'s render grades every world cell with it; marks that are the game speaking (telegraphs, intents, cursors) are laid on after the grade and keep their colour.
- [why] The palette is a grade because one small record recolours everything, including content not yet written, and a new phase costs one record and no sweep over blueprints. This plan fills the Stillness; the other phases get the identity palette (today's colours) until their editions.

- [decision] **The palette is look only.** No rule reads it; it is not saved; sight and light strength are unchanged. `front` grades the item colours it shows in panels with the same function, so the page and the map agree.

- [decision] **Light.** `game` still computes it per tile (ADR 0020). `gui` draws it as a mesh finer than the tiles (each tile cut into sub-quads, the strength interpolated between tile centres), so the falloff shows no tile edges; a glyph takes the light at its tile's centre. The held light may add a soft halo by additive blending (a premultiplied colour with zero alpha). Flicker is the frontend's, from its clock and never from `GameState.rngs`: it changes how light looks, not what is lit. Unlit, unseen ground is black; remembered ground is the palette's dark tone, glyphs only. The stopped clock gives one fixed flicker frame, so shots stay exact.

- [decision] **The page** follows the ruled mock shot: ornament from box characters only, one typeface, the title and death screens given room, words from `docs/words.md` in the voice.

**Rulings (the owner, 2026-11-16, on slice 1's mock shots).**

- [decision] The palette is **Ash**, brighter than first mocked: the dark stays black, the lit ground and the walls must read clearly. Bone "just reads monochrome" and is dropped. Ash reads as a hotter room and Slate as a colder one, which is worth keeping for the Embers and the Rime.
- [decision] The held light's colour stands. It flickers **more, in colour and in intensity**.
- [decision] The page's ornament stands, but the page is **too crammed**: give it room.
- [decision] The title is **ASCII art**, as is traditional; the rest of the title screen stands.
- [decision] The death screen reads **like an epitaph, not a stat callout**.
- [decision] The words are too dry: analytical, robotic. They are to sound jaded and indifferent with some humanity in them. **Person follows whose mind the reader is in**: "you" while the character lives, the name and the third person once they are dead ("Ana is dead.", never "You are dead."), and no text slides between the two (`docs/bible.md`, Tone and The game's own voice, amended the same day).

- [decision] Slice 1b redrew the mock shots to these. The owner passed the redrawn page, title art and epitaph the same day: "We will probably make more passes on the visuals at a later time, but this is sufficient." Slice 4 builds to `docs/look/page.png`, `title.png` and `death.png` as they stand; nothing in `look` waits on the owner any more. One change after: the death screen's text is called the **account** (glossary; "epitaph" is the in-world one), and its told part names no mechanic, and tells rest three ways by what happened (`docs/look.md`, The death screen); slice 4 builds that into `front::text`'s death chain and `docs/words.md`.

## Slices

### 1. The art direction — done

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

### 1b. The mock shots, to the rulings — done

- Delete the Bone and Slate scenes, palettes, PNGs and their sections in `docs/look.md`; keep
  one line there on what Slate showed (Decisions, Rulings).
- Brighten Ash until the walls, the remembered ground and the lit floor read at a glance and
  unseen ground is still black; put the new numbers in `docs/look.md`.
- Draw the chasm so it reads as a drop and not as unlit floor: no floor dots in it, an edge
  the light catches.
- Make the flicker stronger in intensity and in colour (the light moving between a deeper
  amber and a paler one) until each of the strip's four frames differs from its neighbours at
  a glance; record the bounds in `docs/look.md` for slice 3.
- Give the page room: a blank row inside each box above and below its text, a cell of padding
  at each side, a blank row between boxes; keep the ornament. If the side column no longer
  fits its boxes, widen it before trimming any row.
- Draw the title as ASCII art in characters `assets/DejaVuSansMono.ttf` has, restrained (no
  slant, no shadow, no colour), with the menu and the small pool of light as they are.
- Rewrite the death screen as an account in the third person (never "You are dead"), the chain told as a person
  would, its numbers on one dim line beneath; rewrite the page's other new words to the amended
  voice. Start from the drafts in the brief; list every final line under `Open:` for the owner.
- Replace "To rule on" in `docs/look.md` with "Rulings" (Decisions, Rulings) and a short "To
  look at again": the page, the title, the death screen.
- Read each changed PNG once, cropped.

Done when: `scripts/mocks.sh` renders every remaining scene, `docs/look.md` shows them with the
rulings, `scripts/check.sh` is green, the slice is marked done and committed.

### 2. The palette — done

- Add `Palette` to `game/src/phase.rs` and `data/phases.ron` (Decisions, The palette is a
  grade), with the ruled numbers for the Stillness and the identity for the others; a missing
  field is the identity.
- Add `Palette::grade(Rgb) -> Rgb` and apply it in `game`'s render to every world cell, before
  telegraph, intent and cursor marks are laid on.
- If `front::text` hands panel rows an `Appearance` colour, grade it there too.
- Test in `game`: the identity palette changes no cell; a palette with no saturation makes
  every world cell grey; a telegraphed tile keeps its mark's colour under any palette. Pin no
  number from `data/`.
- Write ADR 0032 (the palette is a grade a phase carries; look only).
- Make the mock renderer read `Palette` and call `Palette::grade`, so a mock shot and the game
  cannot drift.
- Run `scripts/fixtures.sh` (the data's format changed), then `scripts/shots.sh --update`;
  read `floor` and `intents` cropped to the map and compare with the ruled mock shot.
- Update `docs/gdd.md` (Look and sound) with a `Now:` line.

Done when: the tests pass, `scripts/shots.sh --check` passes on the new references, `floor`
reads as the ruled mock shot does, `scripts/check.sh` is green, the slice is marked done and
committed.

### 3. Light — done

- In `map_view::draw`, replace the one-quad-a-tile background mesh with a finer one
  (Decisions, Light): cut each tile into sub-quads and interpolate the light strength between
  tile centres. Start at 3 × 3; if a tile edge still shows in the `floor` shot, go finer.
- Colour the light with the palette's light; make unseen ground black and remembered ground the
  palette's dark tone, glyphs only.
- Flicker the held light from the frame clock: strength and reach moving a little, slowly, as
  the ruled flicker strip shows; one fixed frame on a stopped clock.
- If the ruled mock shot has the halo, draw it additively over the lit ground.
- Request a repaint while a light is in view and the window has focus; stop when not.
  Why: the window idles between inputs today, and a flicker needs frames.
- Add a shot `light`: a strip of four frames, the clock stepped between them.
- Test: the flicker function is the same for the same clock, never reads `GameState`, and
  stays inside the ruled bounds; a wall between two lit tiles does not glow from behind (the
  interpolation never lights a sub-quad of an unseen tile).
- Measure the frame time of a full map view in a release build (a bench test or a timed
  `egui_kittest` run of 100 frames); state it in the report. If it is over 8 ms, coarsen the
  mesh before anything else, and report under `Open:` if it stays over (ADR 0031, line 2).

Done when: `floor` shows falloff with no tile edges in it and black beyond, `light` matches the
ruled flicker strip, the frame time is stated and under 8 ms, the shots are updated,
`scripts/check.sh` is green, the slice is marked done and committed.

### 4. The page — done

- Rework `theme::boxed` and the panels to the ruled page mock shot: the ornament, the titles,
  the rules between sections, all from box characters in the one typeface.
- Rebuild the title menu and the death screen to their ruled mock shots, with room around them.
- Take every new word from `docs/look.md`'s ruled page and add it to `docs/words.md` under a
  table for this plan.
- If the In sight box with six wrapped rows and the Look box open overflows the side column,
  cap the rows to what fits and end with "and N more".
  Why: left open by `intents`; the page's new spacing decides the room there is.
- If the ornament needs a glyph `assets/DejaVuSansMono.ttf` lacks, choose one it has.
- Update every reference the page moves; read `menu`, `death` and `play` cropped.

Done when: the three screens match their ruled mock shots, no text leaves its box in any shot,
`scripts/check.sh` is green, the slice is marked done and committed.

### 5. Proof — done

- Read the whole `floor` and `intents` shots once and compare with `docs/look.md`; list what
  departs from it under `Open:`.
- Put the built shots in `docs/look.md` beside the mock shots they came from.
- Update `README.md` (what the screen shows), `docs/gdd.md` (Look and sound: `Now:`),
  `gui/CLAUDE.md` (`map_view.rs`'s line, the mock shots) and `docs/roadmap.md` (mark `look`
  built, Next).
- Run `scripts/plans.sh --sync`.

Done when: `scripts/shots.sh --check` and `scripts/check.sh` are green, the docs above are
updated, the slice is marked done and committed.

## Out of scope

- Motion of any kind but the light's flicker: slides, leans, recoil, the held frame, deaths,
  water and grass moving, weather, particles, a glyph atlas. That is `motion`.
- Sound, and choosing an audio crate (`sound`).
- Palettes for the Embers, the Rime, the Tempest and the Mire; the Castle's look.
- Light from anything but the held light, and light as a rule (the GDD's Darkness).
- The Stillness's wrong detail (bible, Look and sound): content, for the owner.
- A tileset or new sprite art; a wgpu paint callback; any post-process.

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
- builds_on [[0031-stay-on-eframe]]
- relates_to [[gui]]
- relates_to [[intents]]
- relates_to [[phases]]
- relates_to [[GUI terminal look]]
- relates_to [[Engine line]]
