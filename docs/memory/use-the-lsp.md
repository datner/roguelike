---
title: Use the LSP
type: memory
permalink: roguelike/memory/use-the-lsp
summary: LSP first for symbols; rg only for non-symbol text
---

# Use the LSP

Use the `LSP` tool (deferred; load with ToolSearch `select:LSP`) for code navigation: `documentSymbol` for a file's outline, `goToDefinition`, `findReferences`, `incomingCalls`, `hover` for types. Fall back to `rg` only for text that isn't a symbol (strings, log messages, RON data, docs) or while the server is still indexing.

## Observations
- [rule] LSP first for symbols, definitions, references and callers; rg only for non-symbol text
- [why] The user: "use the LSP from now on" (2026-10-22), after it went unused through the gui cycle despite CLAUDE.md; rg and wide reads cost far more tokens and give same-name noise.
- [apply] Load it at the start of a coding task. The first cross-file query can return nothing while rust-analyzer indexes; `documentSymbol` works at once, so outline with it and retry references later rather than concluding there are none.

## Relations
- part_of [[Memory]]
- relates_to [[Use the project tools]]
