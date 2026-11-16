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

### Palettes

Each palette is a grade over the game's own colours: how much colour a thing keeps (`sat`), the
tone what is lost leans to, the colour of the held light, the colour of the dark, how much of its
colour remembered ground keeps, and how far tones are pulled to the middle (`contrast`). Slice 2
of the plan makes it data a phase carries.

| | Ash (recommended) | Bone | Slate |
| --- | --- | --- | --- |
| sat | 0.10 | 0.15 | 0.18 |
| tone | 255, 255, 255 (neutral) | 200, 190, 175 (warm grey) | 120, 140, 175 (cool blue-grey) |
| held light | 255, 190, 120 (amber) | 245, 240, 230 (near white) | 255, 190, 120 (amber) |
| dark | 0, 0, 0 | 0, 0, 0 | 5, 7, 11 |
| remembered | 0.50 | 0.50 | 0.50 |
| contrast | 1.0 | 1.0 | 0.72 |
| blood | 120, 34, 30 | 120, 34, 30 | 120, 34, 30 |
| intent tint | 70, 50, 10 | 70, 50, 10 | 70, 50, 10 |

The held light, in all three: reach 11 tiles, strength 24% toward the light's colour at the
holder, falling to nothing at the edge (strength falls as the 1.5th power of the linear falloff,
so the pool is dense at the middle and soft at the rim). Glyphs dim from 100% to 45% across it;
creatures do not dim.

Slate's starting numbers (sat 0.15, tone 150, 165, 185) were too close to Ash to tell apart and
were moved by eye to the ones above.

### Ash at rest

![Ash at rest](look/ash-rest.png)

The world in neutral greys, a tenth of its colour left. The pool is the only warm thing; water
(`~`) and grass (`"`) read by glyph, not by colour. The chasm is a black hole where the light
does not reach. Remembered ground is dim dots and wall pieces; the rest is black.

### Ash in a fight

![Ash in a fight](look/ash-fight.png)

The ochre intent tint (two tiles, east of the visitor) is the loudest colour on screen, as the
game's marks should be; the struck goblin is a pale block with a black glyph; the blood is a dull
dark red on the ground, never bright.

### Bone at rest

![Bone at rest](look/bone-rest.png)

### Bone in a fight

![Bone in a fight](look/bone-fight.png)

Warm greys and a near-white light: the room reads as lit by something cold and clean. The pool is
grey, not warm; the ochre tint is the only colour.

### Slate at rest

![Slate at rest](look/slate-rest.png)

### Slate in a fight

![Slate in a fight](look/slate-fight.png)

Cool blue-grey glyphs at lower contrast, the warm pool against them. Reads calm and wet; the
glyphs are the hardest to read of the three.

### The flicker strip

![The flicker strip](look/flicker.png)

Four frames of the held light in Ash, cropped round the visitor, the chasm edge below. The reach
moves between 90% and 106% and the strength between 80% and 120%; no frame is dark and none is
flat. This is one range to rule on; the game would step through it slowly (a few frames a
second), never randomly per frame.

### The page

![The page](look/page.png)

The whole window in Ash: map, side panel, log and status. The ornament is a double outer frame
with single rules between sections and each title in a cartouche (`╡ Where ╞`), the status line
above a hairline of `╌`. Dim for labels, plain for values, bright for the title and the name, the
amber `/` for the torch (the held light's colour) and the ochre `strikes you` (the game
speaking). The panel's words are the ones in the game today.

### The title screen

![The title screen](look/title.png)

"Those Who Came" in a ruled box with room round it, the menu below the rule, the chosen row in
reverse video, and below the box one visitor in a small pool of light in the black.

### The death screen

![The death screen](look/death.png)

The life as a ruled page: the name and "is dead", the chain, the best skills, the line about the
camp. No light, no colour. The words are the game's today, in the bible's "Death" voice.

## What a mock shot is not

- **The pool's edge** is stepped by tile in some places: the mocks go through today's
  `map_view::draw`, whose mesh is one quad a tile. Slice 3 cuts it finer.
- **Strength at the edge** falls to nothing; `light::lit_by` uses (reach + 1)², which leaves a
  small step. Slice 3 matches the mocks.
- **The chasm** is drawn in (80, 80, 140), a little brighter than the game's (70, 70, 120), and
  is not lit: the light does not reach down.
- **Blood and the struck tile** are laid on after the grade, and the blood is a mark with its
  own colour, not content graded to grey.
- **Box characters** on the page are drawn one to a cell and a little larger than the text, so
  rules meet between rows (the font's box glyphs are 1.16 em tall and a row is 20 px). The game's
  panels draw their frames with strokes today.
- **Page words** are the game's, but the log lines, names and numbers are illustrative.

## To rule on

1. **The palette.** Ash, Bone or Slate. Recommended: Ash.
2. **The held light.** Its colour (amber, or near white as in Bone), its strength and its
   reach, and the flicker's range.
3. **The page's ornament.** Double outer frame, single inner rules, titles in cartouches, as
   shown; or single rules only; or none beyond the rules.
4. **The title.** The ruled box with the visitor's light below it, as shown, or the box alone.
5. **The death screen.** The ledger page, as shown, or the same with the visitor's last glyph
   left in the dark under it.
6. **Smaller.** Blood as a mark that keeps its colour in every palette; the chasm as a black
   hole; remembered ground at half the glyph's colour.

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[bible]]
- relates_to [[look]]
