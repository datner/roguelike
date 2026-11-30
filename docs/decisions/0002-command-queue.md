---
permalink: roguelike/decisions/0002-command-queue
title: 0002-command-queue
type: adr
status: accepted
---

# 0002 — World mutation only through a command queue

Date: 2026-09-27

## Context
Qud-style parts react to events and change other entities.

## Decision
- [decision] Input handlers and systems push `Command`s onto the queue on `GameState`. The applier in `game/src/command.rs` drains the queue and applies each one.
- [why] Mutations go through the queue because mutating the hecs `World` from inside handlers fights the borrow checker (live query borrows) and makes bugs hard to trace.
- [decision] Handlers read state, drop their borrows, then write; follow-up effects are pushed as further commands rather than applied recursively.

## Consequences
- Borrowing stays simple; every state change has one entry point to log, replay, or test.
- Ordering is explicit: a command sees the effects of every command applied before it.
- Part behaviour is expressed as event handlers that see `&World` and emit commands (see `game/src/event.rs`); the queue is what keeps them borrow-free. Handler ordering lives in `game/src/prio.rs`.

## Relations
- part_of [[Decisions]]
