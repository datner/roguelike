---
title: Art direction
type: note
permalink: roguelike/look
---

# Look

The art direction: what the game looks like, in general and in the Caves in the Stillness, with
mock shots to react to. It is ruled on by the owner before any drawing code changes (plan:
`docs/plans/look.md`). Words: `docs/bible.md` (Look and sound), `docs/gdd.md` (Look and sound).

A **mock shot** is a real PNG drawn by `scripts/mocks.sh` from a scene file in `docs/look/scenes/`,
through the game's own map drawing and its font, so the pixels are the ones the game will make,
bar the departures listed under "What a mock shot is not". Re-render with `scripts/mocks.sh
[scene...]` (needs the GPU).

## Rules of the look

One line each, and what it forbids.

1. **Glyphs, made beautiful.** The terminal look stays as chrome and constraint. Forbids a second
   typeface, rounded or shadowed panels, and art that replaces the glyph.
2. **The phase is the palette.** A shot names its phase without a caption. Forbids colour in a
   phase's world that its palette does not give, and one palette for every phase.
3. **The Stillness is nearly without colour.** It is the clue in the look as in the rules, so
   nothing in it is tinted by a phase. Forbids colour as decoration.
4. **Light is the actor, and dark is black.** The held light flickers; what it does not reach is
   black, not grey. Forbids ambient fill, a lit floor with no source, and a grey dark.
   What the player sees by dark sight alone (a tile in view that no light reaches) is drawn as
   remembered ground is (the palette's `remembered`), a creature or item on it at the same dim in
   its own colour; a lit tile is drawn in its light. The far dark stays black (`dark` shot).
5. **In the Stillness the held light is the only warmth.** Forbids a second warm thing on screen
   that is not the game speaking (an intent, a telegraph).
6. **People are small, the dark is large.** A visitor is one glyph with black all round the
   room. Forbids a view that fills the window with lit ground.
7. **The place is not dressed as evil.** Stone, water and weather. Forbids skulls, a red glow and
   a bright blood; blood is dull.
8. **The game speaking keeps its colour.** Intents, telegraphs, cursors and struck tiles are laid
   on after the grade, so they read in any palette. Forbids grading them.
9. **The page is plain and careful.** Thin rules, one typeface, ornament from box characters, a
   title and a death screen given room. Forbids ornament that is not a box character and colour on
   the chrome.
10. **The page speaks in the game's voice.** Plain, quiet, dry; nothing announced. Forbids "hero",
    exclamation marks and words not in `docs/words.md` or the bible's voice.

Not here: motion (nothing teleports, the ground is alive) is the `motion` plan, sound the `sound`
plan; the light's flicker is the one motion in `look`.

## The Stillness in the Caves

One cave room, roughly 40 × 22 tiles in a window with black all round it: a pool of water west of
the visitor, a patch of grass, a chasm to the south-east, and ground the visitor has walked
remembered dimly at the edges. The visitor (`☺`) stands a little left of centre with two goblins
near. At rest the goblins stand about; in a fight one goblin aims along two tiles (the ochre
intent tint), the visitor has struck the other (reverse video) and a little blood is on the
ground. Everything is drawn once as the game draws it today, then graded by the palette.

### The palette: Ash

Ash is a grade over the game's own colours: how much colour a thing keeps (`sat`), the tone what
is lost leans to, the colour of the held light at rest and at each end of its flicker, the colour
of the dark, how much of its colour a lit glyph keeps at the rim of the light (`dim`), how much
remembered ground keeps (`remembered`), and `gain`, how much brighter the world is drawn than the
grade gives. It is data a phase carries: the Stillness's entry in `data/phases.ron` (ADR 0032), which the mock shots read.

| | Ash |
| --- | --- |
| sat | 0.10 |
| tone | 255, 255, 255 (neutral) |
| held light | 255, 190, 120 (amber) |
| light, deep end | 255, 140, 60 |
| light, pale end | 255, 228, 180 |
| dark | 0, 0, 0 |
| gain | 1.9 (was 1.0: the first mock was too dim) |
| dim | 0.70 (was 0.45) |
| remembered | 0.55 (was 0.50, on the then dimmer glyphs) |
| contrast | 1.0 |
| blood | 120, 34, 30 |
| intent tint | 70, 50, 10 |

The held light: reach 11 tiles, strength 42% toward the light's colour at the holder (was 24%),
falling to nothing at the edge (strength falls as the 1.5th power of the linear falloff, so the
pool is dense at the middle and soft at the rim). Glyphs dim from 100% to 70% across it;
creatures do not dim. Unseen ground is black.

Bone (warm greys, a near-white light) read as monochrome and is dropped. Slate (cool blue-greys at
low contrast) read as a colder room, Ash as a hotter one; keep Slate's idea for the Rime and
Ash's for the Embers (plan `look`, Decisions, Rulings).

### Ash at rest

![Ash at rest](look/ash-rest.png)

The pool is the only warm thing; water (`~`) and grass (`"`) read by glyph, not by colour. The
walls, the lit floor and the remembered ground read at a glance and the rest is black. The chasm
has no glyphs inside it: it is a black hole, and where it meets ground a rim of `░` catches the
light, so it reads as a drop and not as unlit floor.

### Ash in a fight

![Ash in a fight](look/ash-fight.png)

The ochre intent tint (two tiles, east of the visitor) is the loudest colour on screen, as the
game's marks should be; the struck goblin is a pale block with a black glyph; the blood is a dull
dark red on the ground, never bright.

### The flicker strip

![The flicker strip](look/flicker.png)

Four frames of the held light in Ash, cropped round the visitor, the chasm rim below: at rest,
deep and low, pale and high, pale and low. The bounds (`game::Flicker`, which the mock reads
too), each a scale on the lit values above:

| | low | high |
| --- | --- | --- |
| reach | 0.86 | 1.12 |
| strength | 0.60 | 1.40 |
| colour | 255, 140, 60 (deep amber) | 255, 228, 180 (pale) |

The colour moves along the line from the deep end through the resting amber to the pale end. A
frame is a point in these three. The game moves through them as a flame does: near rest with a
small quick shiver most of the time, a gutter at irregular moments (down in a twentieth of a
second, back unevenly, sometimes twice), a flare now and then, restless while a draught passes
and calm between. Never a smooth swell up and down, and never a new random point each frame. It
is a function of the frontend's clock, not `GameState.rngs`. The same bounds
are in `scenes/flicker.scene`; the light's three colours are in `data/phases.ron`.

Fire moves its light (plan `fixed-lights`, slice 2; ruled by the owner, 2026-12-01, on the
`sway` frames: "This is good"): every pool, the held light's too, leans. The flame leans one way at a time, a
draught's direction that wanders over seconds, so the pool goes lopsided: its reach stretches on
that side and pulls in on the other (35% of the reach at most), and its heart goes over with it
(a tile at most). How far it leans is noise of three speeds, more while a draught passes; a
gutter is the flame blown over, so it leans hard as it dims and stands back up as it climbs, and
a flare stands it upright. Its edge also bulges in three drifting tongues (2, 3 and 5 round the
pool, 20% of the reach at most together), and the strength's swing reaches the tiles beside the
flame at a fifth and the rim in full. At rest none of it moves. Why so far: light is drawn per
tile, so the first try's sway of half a tile and lobes of 15% changed a few levels of colour and
read as nothing (the owner: "exactly identical"). The measure (`light::tests::how_alive`, a
torch of reach 11 over a minute) puts the pool's bright centre a tile and a quarter from rest on
average (it was 0.01 before the slice, 0.16 at the first try) and its light 18% to one side at
the median (0.4%, 2.7%); the centre moves half a tile in a tenth of a second at most, since a
gutter or flare bends the flame over 0.6 s rather than at once. The `sway` shot is the torch's pool in a cave room above a corridor,
half a second a frame.

### The page

![The page](look/page.png)

The whole window in Ash: map, side panel, log and status, with room. Each box has a blank row
above and below its text, a cell of padding at each side, and a blank row between boxes; the
side column is 34 cells wide. The ornament is a double frame with each title in a cartouche
(`╡ Where ╞`), the status line above a hairline of `╌`. Dim for labels, plain for values, bright
for the title and the name, the amber `/` for the torch (the held light's colour) and the ochre
`strikes you` (the game speaking). The log and the In sight box are the living character's, so
second person.

### The title screen

![The title screen](look/title.png)

"THOSE WHO CAME" as ASCII art in the double box characters the page's ornament already uses
(the figlet "Calvin S" letterforms), no colour beyond the bright of the title, in a ruled box,
the menu below the rule, the chosen row in reverse video, and below the box one visitor in a small
pool of light in the black. A second try, 3 x 5 letters of full blocks (`█`), was dropped: its
rows do not join in this font (a block glyph is shorter than the 20 px row), it read as an arcade
sign, and it filled the screen.

### The death screen

![The death screen](look/death.png)

The life as a ruled page, in the voice of the bible's "Death": the name and "is dead", the chain
told, the numbers on one dim line, a hairline, the line about the camp. Nobody is in the
character's mind once they are dead, so it is the name and the past tense, third person, and no
"you" anywhere on it. No light, no colour. Its words:

> Ana is dead.
> A wanderer.
>
> A goblin's blow ended it. There were two of them,
> and Ana had been tired for a while.
>
> Ana got as far as the third floor of the Caves,
> and was good with a bow, for what that was worth.
>
> Blow 5. Outnumbered by 2. Rest 0.
> ╌╌╌
> The camp will be ruins by the time anyone else comes.
>
> Any key

This text is the **account** (`docs/glossary.md`), not an epitaph. Its told part never names a mechanic (the owner, 2026-11-16): rest is a limit the game sets,
so the told part says what a person would have seen, and only the dim line of numbers says
"Rest 0". Rest is told three ways, by what happened: none left, "had been tired for a while";
killed while resting, "Ana was asleep when it started."; killed within a few turns of
finishing a rest, "Ana had only just woken." With rest to spare and none of these, the told
part says nothing of it.

## What a mock shot is not

- **The pool and its edge** are the game's now (slice 3): by the owner's ruling the mesh cuts each tile into two flat half-tile columns whose strength snaps to a few levels, so the pool shows stepped bands, not a smooth falloff (the mocks and older shots predate this); overlapping lights blend. The strength is the 1.5th power of the linear falloff, nil at the edge (`game::fade`, `game::strength_bp`).
- **The chasm** is drawn in (110, 110, 170), brighter than the game's (70, 70, 120), and its rim
  is drawn by the game as well (slice 3: `render_layers`, `░` on the tiles beside lit ground).
- **Blood and the struck tile** are laid on after the grade, and the blood is a mark with its
  own colour, not content graded to grey.
- **Box characters** on the page are drawn one to a cell and a little larger than the text, so
  rules meet between rows (JuliaMono's box glyphs are 1.7 em tall against a 1.175 em line, so they are set at `CELL.y / 1.175`; a row is 20 px; ADR 0044). The game's
  panels draw their frames with strokes today.
- **Page words** are illustrative: the log lines, names and numbers are made up for the shot.

## The built game, beside its mocks

The shots the game makes (`scripts/shots.sh`, references in `gui/tests/snapshots/`, drawn from the
frozen `fixtures/data/` so the hero is called "hero") against the mocks above. The window is
136 × 46 cells, 1360 × 920 px.

| Built | Mock |
| --- | --- |
| ![floor](../gui/tests/snapshots/floor.png) | ![the page](look/page.png) |
| ![intents](../gui/tests/snapshots/intents.png) | ![Ash in a fight](look/ash-fight.png) |
| ![menu](../gui/tests/snapshots/menu.png) | ![the title](look/title.png) |
| ![death](../gui/tests/snapshots/death.png) | ![the death screen](look/death.png) |

`light` is the flicker strip (`gui/tests/snapshots/light.png`) and `chasm` a floor with a chasm's
`░` rim in view (`gui/tests/snapshots/chasm.png`, the rim at the foot of the pool). `boulders`
is two boulders east of the hero and two rubble tiles west (`gui/tests/snapshots/boulders.png`).

- **The boulder is `●`**, rubble's warm grey a step brighter (175, 155, 125): these rules name
  nothing for ground that blocks walking but not sight, so it is drawn as rubble is, a step
  heavier (plan `ranged`, slice 6; open for the owner).

**Departures from the mocks and the rules, as built (slice 5):**

- The mocks' room is a hand-made one; the floor is a generated cave, so the pool shows less
  floor and more wall, and `play` is the camp's tents.
- **Walls in view draw at full white**, brighter than the mock's (open for the visual pass).
- **The pale end of the flicker reads khaki**, not the mock's pale amber.
- **The chasm rim may be heavy**: seen once, it is a small dotted block (open).
- **920 px of window height is tight** on a 13-inch laptop (open).
- The real character box is taller than the mock's, so the window is 136 × 46 cells, not the mock's.
- The torch's `/` in the Equipment box is white, not the mock's amber (rule 5; open).
- The log is all bright, where the mock dims its older lines (open). It now carries colour: each
  line class has a text colour and some a band, a quiet rail (shapes, and an actor's glyph in its
  colour) sits in the gutter, and long lines wrap (plan `log-colour`; shot `log-colour`).
- The log opens on debug lines the mock had no room for ("Seed: 3", "--seed ignored ...") and the
  character is "hero" (the fixture's name; rule 10 forbids the word in play, a new game asks a name).
- The "In sight" box is plain text, as in the mock (the page text above says its `strikes you`
  is ochre; neither shows it, open).
- The title's pool of light has its colour hard-coded to the Stillness's, not read from the phase.
- The death screen shows the account whole: a killer, the numbers line, then the camp line.
  `death`'s run is a real death (auto-explore and waiting on the first floor until a goblin
  kills the hero), so it is exact for this fixture only.

Ground look (docs/plans/terrain-look.md): floor, wall and chasm draw a still glyph and shade from `game/src/surface.rs`, a hash of the tile's position and the place, never an RNG. Floor is `.` (`·` on 15%) at 80 to 100% of its grey, darker against a wall or by deep water: brightness, never hue. A cave wall is a solid `█` at 85 to 100%, and each outer corner of it (open ground on two adjacent sides, wall on the other two) is the triangle filled toward its walls (`◢ ◣ ◤ ◥`), so a dug staircase reads as a slope (docs/plans/wall-fill.md); a wall in no one's view stays `#`; a Castle wall (`walls: Masonry`) is box lines (`═ ║ ╔ ╗ ╚ ╝ ╠ ╣ ╦ ╩ ╬`, `■` alone) joined to its neighbouring faces and doors (a wall beside a door ends at it, so no tee ticks toward a corridor's unseen walls; a doorless corridor mouth is a gap by design). Wall colour is the grey graded by the held light, so Castle walls read warm near the torch. The `pit` shot (`game::testing::lay_pit`, a 7 × 7 chasm in a lit room) shows a chasm's black inside. A chasm's rim is `:` (`░` where light meets it) and its inside blank, black. Box, block and Legacy Computing glyphs are stretched to fill their tile (`map_view::fills`); everything else stays centred. A map glyph is told apart by shape, not hue: no two kinds of thing share one where they can stand together (items with terrain, furniture with creatures); a creature letter stays a creature's.

## Rulings

The owner, 2026-11-16, on the first mock shots (full text: plan `look`, Decisions).

- **Ash**, brighter than first mocked. Bone "just reads monochrome" and is dropped; Slate and Ash
  read as colder and hotter rooms.
- The held light's colour stands; it flickers more, in colour and in intensity.
- The page's ornament stands, with more room.
- The title is ASCII art.
- The death screen reads like an epitaph, not a stat callout. [clarified: the screen's text is the account; an epitaph is the grave's words (glossary)]
- The words are jaded and indifferent with some humanity, never analytical or robotic.
- **Water is `~` and `≈`** (the owner, on motion): the second glyph, which the plan chose and the
  rules of the look do not name, is fine.
- **The torch flickers organically and erratically** (the owner, 2026-11-17, in the game): the
  first flicker, summed waves, was "like a LED with a dimmer". The flicker strip's rule above is
  the answer; the owner saw it in the window and had fire move it further (next entry).
- **The log may carry colour, even in the Stillness** (the owner's ask, 2026-11-29, plan
  `log-colour`): log lines are the game speaking (rule 8), so their class colours and bands are
  allowed; the box, its title and the rail are chrome and stay plain (rule 9).
- **The inventory may carry colour** (the owner's ask, 2026-12-13, plan `pack`): section headings
  are rules in their tone, glyphs in the item's colour, the `new` tag in the growth green; names,
  the box, its title and the hint stay plain (rule 9), so a row never reads as a heading.
- **Fire leans its light** (the owner, 2026-12-01, plan `fixed-lights`, slice 2, second try): the
  first try, a half-tile sway, was "exactly identical" and "not organic at all"; the lean, lobes
  and heart-weighted swing in "Fire moves its light" above are ruled as built: "This is good,
  continue to the end".
- **Fixtures: a wall fixture is drawn vivid, and its light must be seen** (the owner, 2026-12-01,
  plan `fixed-lights`, slice 4, on the `sconce` shot): a thing on a wall (a sconce's `Y`) is drawn
  over its wall at 60% of a tile in its own colour, never tinted by the tile's light ("the Y blends
  into the wall too much"); a shot of a fixed light is taken without the hero's torch, so the pool it
  throws on the floor and the wall is plainly its own ("we're trying to see the light the sconce is
  emitting").

## Motion, built

Motion (plan `motion`, ADR 0033) is checked as strips on the stopped clock, left to right, beside the
rules above (`scripts/shots.sh`, references in `gui/tests/snapshots/`):

- `slide`: a step's slide in five frames, the view scrolling with it.
  ![slide](../gui/tests/snapshots/slide.png)
- `blow`: a heavy blow: before, the lean, the contact held (the struck in reverse video), the recoil, after.
  ![blow](../gui/tests/snapshots/blow.png)
- `dying`: the same blow killing: the contact held, the recoil, the glyph sinking through blood to bare ground.
  ![dying](../gui/tests/snapshots/dying.png)
- `ground`: a pool at 0, 2 and 4 s (water swapping `~` and `≈`, breathing), then grass leaning as the hero steps off it.
  ![ground](../gui/tests/snapshots/ground.png)
- `dust`: the pool of light at 0, 4 and 8 s, then a step east with the motes turning aside.
  ![dust](../gui/tests/snapshots/dust.png)
- Shots of light (`embers`, `sconce`) are drawn under the baseline palette (`GameState.baseline`, `Palette::BASELINE`: the identity), so a light shows its own tint, not a phase's grade.
- `embers`: the hero's torch at 6.0, 6.7 and 7.4 s, each frame 5 × 4 tiles with the hero at the bottom centre. `PERIOD`, `LIFE` and the rest are draft numbers from `fixed-lights` slice 5, tuned by eye later.
  ![embers](../gui/tests/snapshots/embers.png)
- `opening`: a trip making an opening (plan `openings`): before, the burst (a jolt lighter than the
  player's hurt, the `!` leaving the glyph), the `!` rising, hovering in the intent ochre, spent;
  under them the whole map at the burst, for the streaks at the view's edges (thin lines, fading
  inside half a second). F3 and `--still` keep the `!`, unbobbing, and drop the rest.
  ![opening](../gui/tests/snapshots/opening.png)
- `ripple` (plan `ripple`): a heavy blow's faint pale ring leaving a creature at 0.3, 0.7, 1.2 and 1.8 s, flat per half-tile column, pushing the glyphs it crosses. The owner's ruling: it is not light, so rules 4 and 5 do not forbid it, and the game may look cool.
  ![ripple](../gui/tests/snapshots/ripple.png)

The capture the 0.0 gate judges is `docs/look/capture.mp4`: thirty seconds on the fixture
floor, 30 frames a second, every motion on. Remake it with `nix develop -c scripts/capture.sh`
(`scripts/capture.sh` header). F3 and `--still` turn every motion off; the light's flicker stays.

**Open for the owner's later pass:**

- With sprites on (F2), a dying creature only fades, and a water tile's sprite is unchecked.
- Dust's `FAINT` and `RADIUS` (`gui/src/dust.rs`) were tuned by eye to show against the floor's dots.

## To look at again

1. **The page**, with its room.
2. **The title**, the art and the box round it.
3. **The death screen**, its words above all.

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[bible]]
- relates_to [[look]]
