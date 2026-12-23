---
title: 0043-one-writer-per-component-with-an-invariant
type: adr
status: accepted
permalink: roguelike/decisions/0043-one-writer-per-component-with-an-invariant
---

# 0043 — One writer per component with an invariant

Date: 2026-12-14

## Context
ADR 0002 and 0037 say when the world may change (a verb's Do or bookkeeping), not who may change a given component. An audit found `Health` written in `damage.rs`, `health.rs` and twice in `rest.rs`, `Position` in `command/movement.rs` and twice in `dive.rs`, and `craft.rs` editing the insides of `Weapon`, `Projectile`, `Armor`, `OnHit` and `Focus`. Each write was legal, but a rule about a component (health never above max, a damage range never below zero, every move told to the effects stream) lived wherever someone last wrote it, and anything that must follow a write (an index of where things are) would have had several places to hook.

## Decision
- [decision] **A component with an invariant has one writing module.** `Health` is written only by `health.rs` (`take`, `heal`, `fill`, `refresh`); `Position` only by `command/movement.rs` (`relocate` for a move the effects stream shows, `place` for an arrival on a new floor); `Energy` only by `time.rs` (`spend_energy`, `advance_clock`), which already decides who acts next.
- [decision] **An ast-grep rule per owned component enforces it.** `health-owner`, `position-owner` and `energy-owner` refuse a mutable borrow of their component outside its owner (`position-owner` also refuses `give`, `forget` and `parts` of `Position`, so `Stands` cannot drift from it); tests, `testkit` and `testing` are exempt, since setting up a state is not play.
- [decision] **Other modules change a part through its own methods.** Crafting builds a new `Weapon`, `Projectile` or `Armor` from the part's methods (`shifted`, `plus`, `dealing`, `shifted_physical`) and gives it back, so the rule for a sane damage range lives with the part.
- [why] One writer is enforced only where a careless write breaks something; a marker (`Dozing`, `Opportunist`) has nothing to protect, and wrapping it only adds ceremony.
- [why] A lint and not private fields: components are plain data that saves and `view` read field by field, and hecs hands out `&mut` to any holder of the world; a rule says the same thing without touching every reader.

## Consequences
- A component that grows an invariant gets an owner and a rule; the rule's ignores name the owner.
- Building a floor still places things through spawning (`Spawn`); `dive` and `to_bottom` now go through `command::place`.
- Inserting a whole new component value (`state.give`) is not covered; revisit if a bypass that way turns up.

## Relations
- part_of [[Decisions]]
- builds_on [[0002-command-queue]]
- builds_on [[0037-every-action-is-bracketed]]
- relates_to [[0006-time-model]]