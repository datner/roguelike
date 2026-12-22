---
name: rust-analyzer-ssr
description: Use rust-analyzer's Structural Search and Replace (SSR) to refactor Rust code semantically across a workspace, resolving types, imports, and paths.
---

# rust-analyzer Structural Search and Replace (SSR)

Use `rust-analyzer`'s SSR for semantic code transformations in Rust projects.
Unlike regex or `ast-grep`, SSR matches by AST structure and semantic meaning,
understanding type resolution, auto-deref, and path equivalence.

## When to Use

- Refactoring patterns across a codebase (renaming, restructuring, migrating
  APIs)
- Converting between equivalent forms (UFCS to method calls, struct literals to
  constructors)
- Semantic-aware replacements where paths or types may be imported under aliases
  or accessed from different modules

## Basic Syntax

```text
<search_pattern> ==>> <replacement_pattern>
```

Placeholders capture matched code:

- `$name` — matches any expression, type, or pattern in that position
- `${name:constraint}` — matches with constraints (`kind(literal)` or
  `not(...)`)

## How to Invoke (Recommended: Comment Assist)

**Always prefer Comment Assist over the CLI.** The CLI (`rust-analyzer ssr`)
evaluates patterns without a file context and fails with
`"Failed to resolve path"` on any path-qualified pattern (such as
`GameState::new($a, $b)` or `crate::time::take_turn($a)`), working only on bare
method calls (`$v.land($r, $a)`).

### Agent Workflow (pi / `rust_code_action`)

1. **Pick a scope file:** Choose a `.rs` file whose module scope can see every
   path referenced in your search and replacement patterns (or temporarily add
   `use` imports if needed).
2. **Place the rule comment:** Write the rule as a `//` comment on a blank line
   at the **top level of the module** (just below `use` imports, outside
   function bodies or macros):
   ```rust
   // $receiver.land($r, $a) ==>> crate::base::strike::land($receiver, $r, $a)
   ```
3. **Trigger the code action:** Call `rust_code_action` on the comment's line
   and select **`Apply SSR in workspace`** (or **`Apply SSR in file`**).
4. **Clean up:** Delete the `//` rule comment afterward (if the code action does
   not remove it automatically) and remove any temporary `use` imports.
5. **Verify:** Run `cargo check`—if a replacement inserted a path that isn't
   visible from another module, the compiler will point directly to the
   visibility error.

### Alternative Invocations

- **LSP Command (`workspace/executeCommand`):**
  ```json
  {
    "command": "rust-analyzer.ssr",
    "arguments": [{
      "query": "foo($a) ==>> bar($a)",
      "parseOnly": false
    }]
  }
  ```
- **CLI (bare method calls only, no paths):**
  ```bash
  rust-analyzer ssr '$v.land($r, $a) ==>> $v.other($r, $a)'
  ```

## Common Patterns

### Swap function arguments

```text
foo($a, $b) ==>> foo($b, $a)
```

### Convert struct literal to constructor

```text
Foo { a: $a, b: $b } ==>> Foo::new($a, $b)
```

### UFCS to method call

```text
Foo::method($receiver, $arg) ==>> $receiver.method($arg)
```

### Method to UFCS

```text
$receiver.method($arg) ==>> Foo::method($receiver, $arg)
```

### Generic type transformation

```text
Vec<$t> ==>> SmallVec<[$t; 4]>
```

### Match only literals / non-literals

```text
Some(${a:kind(literal)}) ==>> ...
Some(${a:not(kind(literal))}) ==>> ...
```

## Key Behaviors & Gotchas

- **Path Equivalence:** `foo::Bar` matches `Bar` if imported from `foo`, as well
  as aliases like `use foo::Bar as Baz`.
- **Auto-qualification:** Replacement paths are qualified appropriately for each
  insertion site, provided the target item is visible from that module.
- **Auto-parenthesization:** Parentheses are inserted automatically when needed
  (e.g., `a + b` becoming `(a + b).method()`).
- **Comment Preservation:** Comments within matched ranges are preserved.
- **Macro Boundaries:** SSR matches inside macro expansions _only_ when all
  matched tokens originate from the same source (all from the call site or all
  from the macro definition). Matches crossing a macro boundary are skipped.
- **Unsupported Edits:** Cannot modify `use` declarations with braces
  (`use foo::{A, B};`), and single-identifier patterns (`foo ==>> bar`) may be
  rejected if ambiguous.
