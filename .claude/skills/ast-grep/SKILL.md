---
name: ast-grep
description: Structural search, lint rules and rewrites over the Rust code with ast-grep (`ast-grep run -p`, `scan --inline-rules`, sgconfig.yml rules). Use when a question is about the shape of code rather than one symbol or some text — calls with given arguments, match arms on a variant, impls of a trait, X inside Y, "where do we do Z" across the crates — before sending an Explore agent; when adding a lint rule for an invariant; and when carrying out an already-decided migration across many sites.
---

# ast-grep

ast-grep matches the syntax tree: formatting, line breaks and comments don't
matter, but names are not resolved. So pick by the question:

- One symbol (its definition, its references, its callers): the LSP. ast-grep
  can't tell which `new` or which `Skill` a name is.
- One item's text: `scripts/item.sh` (built on ast-grep).
- Prose, strings, comments, `data/*.ron`, `docs/`: rg. ast-grep has no RON.
- A shape across the code: ast-grep, one query. It answers many "sweep the
  crates" questions in a call, exactly; give an Explore agent the query too
  when the answer still needs reading.

## Search

```bash
ast-grep run -l rust -p 'impl Verb for $T { $$$ }' game/src
ast-grep run -l rust -p '$S.run($C.into())' game/src --json=stream | jq -r '"\(.file):\(.range.start.line+1)"'
ast-grep run -l rust -p 'let Ok($P) = $W.get::<&mut $T>($E) else { $$$ };' game/src
```

`$X` is one node, `$$$` any number (arguments, statements). `--json=stream |
jq` gives `file:line` lists or counts (`jq -s length`); add `.text` only when
you need the code. Plain output prints every match with context: pipe it into
`tail` like any output.

Relational and composite queries go through an inline rule:

```bash
ast-grep scan --inline-rules 'id: x
language: rust
rule:
  pattern: $O.push($$$)
  inside: { kind: impl_item, has: { field: trait, regex: ^Verb$ }, stopBy: end }' game/src
```

- `inside` / `has` need `stopBy: end`, or they only look one level away.
- `kind` + `has: { field: name, regex: ... }` matches by name: `function_item`,
  `struct_item`, `enum_item`, `impl_item` (fields `type`, `trait`),
  `match_arm` (field `pattern`), `call_expression` (field `function`),
  `field_expression` (field `field`), `assignment_expression`,
  `compound_assignment_expr`, `mod_item`.
- Exclude tests with `not: { inside: { kind: mod_item, follows: { pattern: '#[cfg(test)]' }, stopBy: end } }`;
  a name regex like `^tests$` misses `odds_tests`.

## A pattern that matches nothing proves nothing

Zero matches exits 0, the same as a wrong pattern. Before trusting an empty or
short answer, make the pattern hit one site you know (`rg -n` for it):

- A path is literal: `hint::fire($$$)` misses `crate::hint::fire(..)`. Match
  the callee by regex instead: `{ kind: call_expression, has: { field: function, regex: 'hint::fire$' } }`.
- A pattern must parse as one Rust node; a fragment like `fn $N` doesn't.
- `--debug-query=ast` on a pattern shows how it parsed; `kind` names come from there.

## Lint rules

`sgconfig.yml` points at `ast-grep/rules/`, one rule per invariant clippy
can't express, run by `scripts/check.sh rules`. Add a rule only when:

- It is a written invariant (the root CLAUDE.md, `game/CLAUDE.md`, an ADR); its
  `message` names which.
- `ast-grep scan` on the current tree reports nothing (fix the code or the
  rule first), and a planted violation fails it.
- `ast-grep/tests/<id>-test.yml` has `valid` cases for the near misses (the
  allowed writer, a same-named field elsewhere) and `invalid` ones for each
  form (`=`, `+=`).

What clippy can do stays clippy's (`disallowed_types`, `disallowed_methods`,
`unwrap_used`). What the borrow checker already refuses (mutating the world
under a live query) needs no rule.

## Rewrites

`ast-grep run -l rust -p 'old($A)' -r 'new($A)' game/src` previews a rewrite;
`-U` applies it. Use it only to carry out a migration already decided in a
plan; many sites wanting the same edit is a design smell first. Run
`cargo fmt` after, since the Edit hook's rustfmt doesn't see it, and review
the diff before committing.
