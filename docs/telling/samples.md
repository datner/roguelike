---
title: Telling samples
type: note
permalink: roguelike/telling/samples
---

# Telling samples

Written by `scripts/tell.sh`: the narrator's tellings of named deaths, 200 each, grouped by angle, at most 6 distinct a angle. Beside each line, the fragment ids it was built from; strike a line by its id. [Claude]: none of these words are the owner's yet.

## The owner's examples

The tired archer's facts, told by the narrator with no history.

- slow-decline, seed 139: Ana had been tired since well before the third floor of the Caves. Tired is how two goblins happen. One of them landed the blow.  
  `spent-tired + depth-since · numbers-tired · blow-landed`
- ironic, seed 507: Ana could put an arrow wherever she liked. The goblin that killed her was close enough to touch. There had been two of them, and she had been tired a while.  
  `skill-arrow · blow-touch · numbers-had-been + spent-while`

## tired archer

Facts: Blow 41, Numbers 50, Spent 65, OutOfReach 60, Depth 35, Skill 30, Favoured 60, Worn 50, NoBigBlow 50.

Angles that fit: ironic 60, slow-decline 50, plain 40.

### ironic (72 of 200)

- Ana had trained for this. She died to the goblin's blow. There were two goblins, which was one too many, and she had nothing left.  
  `skill-trained · blow-died-to · numbers-were + spent-left`
- Ana had trained for this. The goblin that killed her was close enough to touch. It was two goblins against one; she had nothing left.  
  `skill-trained · blow-touch · numbers-against + spent-left`
- Ana had trained for this. The goblin's blow took her. There were two goblins, which was one too many; she had nothing more to give.  
  `skill-trained · blow-took · numbers-were + spent-with-nothing`
- Ana had been good at what she did. The goblin that killed her was close enough to touch. There had been two of them, and she had been tired a while.  
  `skill-good · blow-touch · numbers-had-been + spent-while`
- Ana could put an arrow wherever she liked. The goblin's blow did it. There were two goblins, which was one too many; she had nothing left.  
  `skill-arrow · blow-did-it · numbers-were + spent-left`
- Ana could put an arrow wherever she liked. The goblin's blow did it. There had been two of them, and she had been tired a while.  
  `skill-arrow · blow-did-it · numbers-had-been + spent-while`

### plain (53 of 200)

- The goblin's blow did it, on the third floor of the Caves.  
  `blow-did-it + depth-on`
- The goblin's blow did it, third floor down in the Caves.  
  `blow-did-it + depth-down-in`
- Ana died to the goblin's blow, third floor down in the Caves.  
  `blow-died-to + depth-down-in`
- The goblin killed Ana, on the third floor of the Caves.  
  `blow-killed + depth-on`
- The goblin's blow took Ana, third floor down in the Caves.  
  `blow-took + depth-down-in`
- Ana died to the goblin's blow, on the third floor of the Caves.  
  `blow-died-to + depth-on`

### slow-decline (75 of 200)

- Ana was out of breath, third floor down in the Caves. Two goblins were enough after that. The goblin's blow finished it.  
  `spent-breath + depth-down-in · numbers-after · blow-finished`
- Ana had been tired, third floor down in the Caves. Two goblins were enough after that. The goblin's blow finished it.  
  `spent-tired + depth-down-in · numbers-after · blow-finished`
- Ana had nothing left by then, on the third floor of the Caves. Two goblins were enough after that. Then the goblin's blow, and that was all.  
  `spent-nothing + depth-on · numbers-after · blow-all`
- Ana had nothing left by then, third floor down in the Caves. Two goblins were enough after that. One of them landed the blow.  
  `spent-nothing + depth-down-in · numbers-after · blow-landed`
- Ana had used up what she had, third floor down in the Caves. Two goblins were enough after that. The last of it was the goblin's blow.  
  `spent-used + depth-down-in · numbers-after · blow-last`
- By the end Ana had nothing to spend, third floor down in the Caves. Two goblins were enough after that. The last of it was the goblin's blow.  
  `spent-empty + depth-down-in · numbers-after · blow-last`

## bare

Facts: Blow 40.

Angles that fit: plain 40.

### plain (200 of 200)

- The rat's bite did it.  
  `blow-did-it`
- Ana died to the rat's bite.  
  `blow-died-to`
- The rat's bite took Ana.  
  `blow-took`
- The rat killed Ana.  
  `blow-killed`

## rich

Facts: Blow 60, Numbers 70, Spent 80, JustWoken 70, BadLuck 55, Depth 75, Skill 32, Hurt 65, Worn 80, NoBigBlow 50, Nearly 70, Stayed 80, Beyond 80.

Angles that fit: slow-decline 50, overreach 80, swarmed 70, robbed 55, stayed 80, unready 70, plain 40.

### overreach (36 of 200)

- Oren got as far as the fifth floor of the Caves. He went into it already bleeding, and he had nothing left. The goblin brute's blow finished it.  
  `depth-far · hurt-bleeding + spent-left · blow-finished`
- Nobody before Oren had gone further into the Caves. He was already hurt when it began; he had nothing more to give. The goblin brute's blow finished it.  
  `depth-further · hurt-already + spent-with-nothing · blow-finished`
- Oren had gone down to the fifth floor of the Caves. He was already hurt when it began, and he had nothing left. The goblin brute landed the blow.  
  `depth-down · hurt-already + spent-left · blow-landed`
- It was the fifth floor of the Caves. Oren had carried the last fight into this one; he had nothing left. The last of it was the goblin brute's blow.  
  `depth-floor · hurt-carried + spent-left · blow-last`
- Oren had gone down to the fifth floor of the Caves. He was already hurt when it began; he had nothing left. The last of it was the goblin brute's blow.  
  `depth-down · hurt-already + spent-left · blow-last`
- Nobody before Oren had gone further into the Caves. He was already hurt when it began, and he had nothing left. The goblin brute landed the blow.  
  `depth-further · hurt-already + spent-left · blow-landed`

### plain (19 of 200)

- The goblin brute's blow did it, fifth floor down in the Caves.  
  `blow-did-it + depth-down-in`
- The goblin brute's blow did it, on the fifth floor of the Caves.  
  `blow-did-it + depth-on`
- Oren died to the goblin brute's blow, fifth floor down in the Caves.  
  `blow-died-to + depth-down-in`
- The goblin brute killed Oren, on the fifth floor of the Caves.  
  `blow-killed + depth-on`
- The goblin brute's blow took Oren, on the fifth floor of the Caves.  
  `blow-took + depth-on`
- Oren died to the goblin brute's blow, on the fifth floor of the Caves.  
  `blow-died-to + depth-on`

### robbed (36 of 200)

- One more blow would have done it. Oren missed three times that should have landed, and he should have turned back. The goblin brute's blow finished it.  
  `nearly-one-more · badluck-missed + beyond-turned-a · blow-finished`
- Oren had all but won. He missed three times that should have landed, and he should have turned back. The goblin brute's blow was the end of it.  
  `nearly-all-but · badluck-missed + beyond-turned-a · blow-end`
- Oren had all but won. The good chances went wide; he had come down in no state for it. The goblin brute landed the blow.  
  `nearly-all-but · badluck-wide + beyond-state · blow-landed`
- Oren had all but won. He kept missing what he should have hit, and he should have turned back. Then the goblin brute's blow, and that was all.  
  `nearly-all-but · badluck-kept + beyond-turned-a · blow-all`
- One more blow would have done it. Oren missed three times that should have landed; he should have turned back. The last of it was the goblin brute's blow.  
  `nearly-one-more · badluck-missed + beyond-turned-a · blow-last`
- One more blow would have done it. Oren missed three times that should have landed, and he should have turned back. The goblin brute's blow was the end of it.  
  `nearly-one-more · badluck-missed + beyond-turned-a · blow-end`

### slow-decline (24 of 200)

- Oren was out of breath, fifth floor down in the Caves. He had been tired since well before this fight. Then the goblin brute's blow, and that was all.  
  `spent-breath + depth-down-in · worn-since · blow-all`
- Oren had nothing left by then, on the fifth floor of the Caves. He had been worn thin. The goblin brute landed the blow.  
  `spent-nothing + depth-on · worn-thin · blow-landed`
- Oren had been tired, fifth floor down in the Caves. He had been worn thin. The goblin brute's blow finished it.  
  `spent-tired + depth-down-in · worn-thin · blow-finished`
- Oren had nothing left by then, on the fifth floor of the Caves. He had been tired since well before this fight. The goblin brute landed the blow.  
  `spent-nothing + depth-on · worn-since · blow-landed`
- Oren had gone too long without sleep, fifth floor down in the Caves. He had been tired since well before this fight. Then the goblin brute's blow, and that was all.  
  `spent-sleep + depth-down-in · worn-since · blow-all`
- Oren had been tired since well before the fifth floor of the Caves. He had been tired since well before this fight. Then the goblin brute's blow, and that was all.  
  `spent-tired + depth-since · worn-since · blow-all`

### stayed (29 of 200)

- Oren could have left, and did not; he was already hurt. He had used up what he had. The goblin brute's blow was the end of it.  
  `stayed-left + hurt-was · spent-used · blow-end`
- Oren stayed when he could have gone, and he had been hurt before it began. He had used up what he had. The goblin brute's blow finished it.  
  `stayed-gone + hurt-before · spent-used · blow-finished`
- Oren could have left, and did not; he was already hurt. By the end he had nothing to spend. The goblin brute's blow was the end of it.  
  `stayed-left + hurt-was · spent-empty · blow-end`
- Oren could have left, and did not; he had not healed from the last one. He had nothing left by then. The goblin brute's blow finished it.  
  `stayed-left + hurt-healed · spent-nothing · blow-finished`
- There was a way out, and Oren stayed; he was already hurt. He had used up what he had. The last of it was the goblin brute's blow.  
  `stayed-way-out + hurt-was · spent-used · blow-last`
- Oren could have left, and did not; he was already hurt. By the end he had nothing to spend. Then the goblin brute's blow, and that was all.  
  `stayed-left + hurt-was · spent-empty · blow-all`

### swarmed (24 of 200)

- It was three goblin brutes against one. The goblin brute's blow did it; it had been one fight after another. Oren had used up what he had.  
  `numbers-against · blow-did-it + worn-another · spent-used`
- It was three goblin brutes against one. The goblin brute's blow took Oren, and it had been one fight after another. By the end he had nothing to spend.  
  `numbers-against · blow-took + worn-another · spent-empty`
- It was three goblin brutes against one. Oren died to the goblin brute's blow; he had been worn thin by then. By the end he had nothing to spend.  
  `numbers-against · blow-died-to + worn-thin-p · spent-empty`
- It was three goblin brutes against one. The goblin brute killed Oren, and he had been worn thin by then. He had used up what he had.  
  `numbers-against · blow-killed + worn-thin-p · spent-used`
- Three goblin brutes came at Oren together. The goblin brute's blow did it, and he had been tired a while. He had nothing left by then.  
  `numbers-together · blow-did-it + worn-while · spent-nothing`
- There had been three of them. The goblin brute killed Oren, and it had been one fight after another. He had gone too long without sleep.  
  `numbers-had-been · blow-killed + worn-another · spent-sleep`

### unready (32 of 200)

- Oren was barely awake. The goblin brute's blow took him, and he had been tired a while. He had used up what he had.  
  `woken-barely · blow-took + worn-while · spent-used`
- Oren had only just woken. The goblin brute's blow took him; he had been tired a while. He had gone too long without sleep.  
  `woken-just · blow-took + worn-while · spent-sleep`
- Oren was barely awake. The goblin brute's blow took him, and he had been tired a while. He had gone too long without sleep.  
  `woken-barely · blow-took + worn-while · spent-sleep`
- It came as Oren woke. The goblin brute's blow took him, and he had been tired a while. He had used up what he had.  
  `woken-as · blow-took + worn-while · spent-used`
- It came as Oren woke. He died to the goblin brute's blow, and he had been worn thin by then. He was out of breath.  
  `woken-as · blow-died-to + worn-thin-p · spent-breath`
- It came as Oren woke. The goblin brute's blow took him; he had been worn thin by then. He had gone too long without sleep.  
  `woken-as · blow-took + worn-thin-p · spent-sleep`

## sleeper

Facts: Blow 70, Numbers 50, Asleep 90, Depth 30, Skill 24, Quick 60.

Angles that fit: unready 90, plain 40.

### plain (71 of 200)

- The wolf's bite did it, on the second floor of the Caves.  
  `blow-did-it + depth-on`
- The wolf's bite did it, second floor down in the Caves.  
  `blow-did-it + depth-down-in`
- The wolf killed Tova, second floor down in the Caves.  
  `blow-killed + depth-down-in`
- Tova died to the wolf's bite, second floor down in the Caves.  
  `blow-died-to + depth-down-in`
- Tova died to the wolf's bite, on the second floor of the Caves.  
  `blow-died-to + depth-on`
- The wolf killed Tova, on the second floor of the Caves.  
  `blow-killed + depth-on`

### unready (129 of 200)

- Tova never woke up for it. The wolf's bite did it; the wolf was not alone. It was over fast.  
  `asleep-never-woke · blow-did-it + numbers-not-alone · quick-fast-a`
- It came while Tova slept. They died to the wolf's bite, and two wolves were on Tova. It was over quickly.  
  `asleep-slept · blow-died-to + numbers-among · quick-p`
- It came while Tova slept. They died to the wolf's bite; there were two of them. It was over fast.  
  `asleep-slept · blow-died-to + numbers-of-them · quick-fast-a`
- Tova never woke up for it. The wolf's bite took them; the wolf was not alone. It did not take long.  
  `asleep-never-woke · blow-took + numbers-not-alone · quick-long-a`
- It came while Tova slept. The wolf's bite did it, and there were two of them. It did not take long.  
  `asleep-slept · blow-did-it + numbers-of-them · quick-long-a`
- It came while Tova slept. The wolf's bite did it; two wolves were on Tova. It was over fast.  
  `asleep-slept · blow-did-it + numbers-among · quick-fast-a`

## faller

Facts: Blow 90, Fled 60, OwnDoing 80, Depth 70, Skill 26.

Angles that fit: caught 60, own-doing 80, plain 40.

### caught (67 of 200)

- Bek had been getting away. He managed it alone, fourth floor down in the Caves. The fall into the chasm was the end of it.  
  `fled-getting-away · own-alone + depth-down-in · blow-end`
- Bek ran, and not far enough. He managed it alone; nobody before him had gone so deep. Then the fall into the chasm, and that was all.  
  `fled-not-far · own-alone + depth-deeper · blow-all`
- Bek ran. Nobody else was needed, on the fourth floor of the Caves. The fall into the chasm finished it.  
  `fled-ran · own-nobody + depth-on · blow-finished`
- Bek ran. Nobody else was needed, fourth floor down in the Caves. The fall into the chasm was the end of it.  
  `fled-ran · own-nobody + depth-down-in · blow-end`
- Bek ran. It took nobody else, and nobody before him had gone so deep. The fall into the chasm finished it.  
  `fled-ran · own-took + depth-deeper · blow-finished`
- Bek had turned to run. He managed it alone; nobody before him had gone so deep. The last of it was the fall into the chasm.  
  `fled-turned · own-alone + depth-deeper · blow-last`

### own-doing (84 of 200)

- Bek died of the fall into the chasm, and he had turned to run. He had been good, too. It took nobody else.  
  `blow-died-of + fled-running-p · skill-good-as · own-took`
- The fall into the chasm took Bek, and he had been running. He had been good at it. It took nobody else.  
  `blow-took + fled-running · skill-good-at-it · own-took`
- The fall into the chasm did it, and Bek had turned to run. All his training had come to this. It took nobody else.  
  `blow-did-it + fled-running-p · skill-training · own-took`
- Bek died to the fall into the chasm; he had turned to run. He had been good at it. It took nobody else.  
  `blow-died-to + fled-running-p · skill-good-at-it · own-took`
- Bek died to the fall into the chasm, and he had turned to run. He had been good at it. Nobody else was needed.  
  `blow-died-to + fled-running-p · skill-good-at-it · own-nobody`
- Bek died of the fall into the chasm, and he had turned to run. All his training had come to this. It took nobody else.  
  `blow-died-of + fled-running-p · skill-training · own-took`

### plain (49 of 200)

- The fall into the chasm took Bek, on the fourth floor of the Caves.  
  `blow-took + depth-on`
- The fall into the chasm did it, fourth floor down in the Caves.  
  `blow-did-it + depth-down-in`
- The fall into the chasm took Bek, fourth floor down in the Caves.  
  `blow-took + depth-down-in`
- The fall into the chasm did it, on the fourth floor of the Caves.  
  `blow-did-it + depth-on`
- Bek died of the fall into the chasm, fourth floor down in the Caves.  
  `blow-died-of + depth-down-in`
- Bek died of the fall into the chasm, on the fourth floor of the Caves.  
  `blow-died-of + depth-on`

