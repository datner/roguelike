---
name: ast-grep
description: Structural search, lint rules and rewrites over the Rust code with ast-grep (`ast-grep run -p`, `scan --inline-rules`, sgconfig.yml rules). Use when a question is about the shape of code rather than one symbol or some text — calls with given arguments, match arms on a variant, impls of a trait, X inside Y, "where do we do Z" across the crates — and when adding a lint rule for an invariant or carrying out an already-decided migration across many sites.
---

# ast-grep

It matches the syntax tree (formatting and comments don't matter) but resolves no names. One symbol's definition or uses: the LSP. One item's text: `scripts/item.sh`. Prose, strings, `data/*.ron`, `docs/`: rg. A shape across the code: ast-grep.

## Search

```bash
ast-grep run -l rust -p 'impl Verb for $T { $$$ }' game/src
ast-grep run -l rust -p '$S.run($C.into())' game/src --json=stream | jq -r '"\(.file):\(.range.start.line+1)"'
```

`$X` is one node, `$$$` any number. `--json=stream | jq` gives `file:line` lists or counts (`jq -s length`). Relational queries use an inline rule:

```bash
ast-grep scan --inline-rules 'id: x
language: rust
rule:
  pattern: $O.push($$$)
  inside: { kind: impl_item, has: { field: trait, regex: ^Verb$ }, stopBy: end }' game/src
```

- `inside`/`has` need `stopBy: end`. Kinds: `function_item`, `struct_item`, `enum_item`, `impl_item` (fields `type`, `trait`), `match_arm` (`pattern`), `call_expression` (`function`), `field_expression` (`field`), `assignment_expression`, `compound_assignment_expr`, `mod_item`.
- Exclude tests with `not: { inside: { kind: mod_item, follows: { pattern: '#[cfg(test)]' }, stopBy: end } }`.

## An empty result proves nothing

Zero matches exits 0, same as a wrong pattern: first make it hit one site you know. A path is literal (`hint::fire($$$)` misses `crate::hint::fire(..)`; match the callee by `regex: 'hint::fire$'`); a pattern must parse as one Rust node; `--debug-query=ast` shows how it parsed.

## Lint rules

`sgconfig.yml` points at `ast-grep/rules/`, one rule per invariant clippy can't express, run by `scripts/check.sh rules`. Add one only for a written invariant (its `message` names which), with `ast-grep scan` clean on the current tree and `ast-grep/tests/<id>-test.yml` carrying `valid` near misses and `invalid` forms. What clippy can do stays clippy's.

## Rewrites

`ast-grep run -l rust -p 'old($A)' -r 'new($A)' game/src` previews; `-U` applies. Only for a migration already decided in a plan. Run `cargo fmt` after and review the diff.
