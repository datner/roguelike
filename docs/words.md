---
title: Word list
type: note
permalink: roguelike/words
---

# Word list

The word list shows each line the setting plan changed, before and after, so the owner corrects words in one file and never hunts through source. Plan: `docs/plans/setting.md`.

## Slice 2: names and the data's lines

| Where | Before | After |
| --- | --- | --- |
| `data/dungeons/Caves.ron` name | the caves | the Caves |
| `data/dungeons/Caves.ron` arrival | Goblins prowl these caves. | Stone and standing water. Goblins live here. |
| `data/dungeons/Castle.ron` name | the castle | the Castle |
| `data/phases.ron` Stillness name | the stillness | the Stillness |
| `data/phases.ron` Embers name | the embers | the Embers |
| `data/phases.ron` Rime name | the rime | the Rime |
| `data/phases.ron` Tempest name | the tempest | the Tempest |
| `data/phases.ron` Mire name | the mire | the Mire |
| `data/phases.ron` Stillness wait | You wait until the deep air settles. | You wait. The air below goes still. |
| `data/camp.ron` arrival | You are at camp. Two ways lead down: the caves to the east, the castle to the west. | You are at camp. Two ways lead down: the Caves to the east, the Castle to the west. |
| `data/origins.ron` Duelist summary | Trained with the rapier, the off hand kept free; fencing is already second nature. | Trained with the rapier, the off hand kept free. Already fences. |
| `data/origins.ron` Hedge mage summary | Self-taught in a little fire and a little of the arcane: three spells and a torch. | Taught themself a little fire and a little else. Three spells and a torch. |

Checked and kept: every blueprint `Name` and `Note` that reaches the Caves floor, `data/properties.ron` notes, `data/legacy.ron` gap names.
