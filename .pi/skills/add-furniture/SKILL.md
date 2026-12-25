---
name: add-furniture
description: Add a piece of furniture (bed, anvil, crates, well...) to the camp's content. Use when asked to add, change or recolour furniture a camp building's legend can name. It is one RON file; no Rust.
---

# Add furniture

Furniture is a blueprint in `data/entities/NAME.ron` with the `Furniture` part. A building's legend names it; nothing else lists it. No Rust, no fixtures, no registry.

## Steps

1. **Check it is new.** `cargo rq names` (tool `rq`, command `names`) or `rq show NAME`: a name that exists is an edit, not an add.
2. **Pick a glyph and colour** that no other piece in the same building will share. Glyphs are local to a building's legend, so the entity's `Appearance` glyph is what the camp draws; prefer a distinctive Unicode glyph over an ASCII letter (the bundled font covers nearly all of it, so `▦` beats `c`); it must not read as terrain (`#` wall, `.` floor, `"` grass, `~` water, trees: see `data/tiles.ron`). Colours: wood is brown (140,100,60), metal grey, fire orange, cloth by trade.
3. **Write the file**, named `PascalCase.ron`, copying this shape:

```ron
// Crates.ron — [Claude] draft. Furniture a building's legend names (docs/specs/camp-generation.md).
(
    components: [
        Name("crates"),
        Appearance(glyph: '=', fg: (150, 110, 70), bg: (0, 0, 0)),
        Furniture,
        BlocksMovement,
    ],
)
```

   - Always `Name`, `Appearance`, `Furniture`.
   - `BlocksMovement` on every piece the player cannot walk through. `Furniture` is a bare marker (no fields); a walkable piece (a rug) just omits `BlocksMovement`. `BuildingSite` and `Rug` are the walkable examples.
   - `KeepsClear(n)` only when other furniture must stay n tiles away (a fire: 1, a workbench: 1). Most pieces have none.
   - The `Name` is lowercase, plain, and what the player reads in the log; use `docs/bible.md` voice (no "prop", "decor").
4. **Use it**: add `'x': "Crates"` to a building's `legend` and put `x` in a `core` or `pieces` stamp (skill `add-building`). An entity no legend names is dead content; say so in your report rather than adding it silently.
5. **Check.** `cargo_test` with package `game` and filter `camp::` (the shipped catalogue loads, every legend glyph must name a `Furniture` blueprint), then `project_check` (changed). No `cargo balance`: furniture has no numbers.

## Don'ts

- Don't add a part for use or contents (a bed that rests, a chest that holds): that is a design talk, not furniture.
- Don't copy the file to `fixtures/data/` unless the owner asks or the format changed; `scripts/fixtures.sh FILE` does it when needed.
- Don't edit `docs/specs/camp-generation.md`'s furniture list for a single piece; its `...` covers them.
