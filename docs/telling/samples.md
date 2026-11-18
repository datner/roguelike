---
title: Telling samples
type: note
permalink: roguelike/telling/samples
---

# Telling samples

Written by `scripts/tell.sh`: the narrator's tellings of named deaths, 200 each, grouped by angle, at most 6 distinct a angle. Beside each line, the fragment ids it was built from; strike a line by its id. [Claude]: none of these words are the owner's yet.

## The owner's examples

The tired archer's facts, told by the narrator with no history.

- slow-decline, seed 59: Ana had been tired since well before the third floor of the Caves. Tired is how two goblins happen. One of them landed the blow.  
  `spent-tired + depth-since · numbers-tired · blow-landed`
- ironic, seed 507: Ana could put an arrow wherever she liked. The goblin that killed her was close enough to touch. There had been two of them, and she had been tired a while.  
  `skill-arrow · blow-touch · numbers-had-been + spent-while`

## tired archer

Facts: Blow 41, Numbers 50, Spent 65, OutOfReach 60, Depth 35, Skill 30, Favoured 60, Worn 50, NoBigBlow 50.

Angles that fit: ironic 60, slow-decline 50, plain 40.

Ornaments: 36 of 200 tellings.

### ironic (72 of 200)

- Ana had trained in archery. She died to the goblin's blow. There were two goblins, which was one too many, and she had nothing left.  
  `skill-trained · blow-died-to · numbers-were + spent-left`
- Ana had trained in archery. The goblin that killed her was close enough to touch. It was two goblins against one; she had nothing left.  
  `skill-trained · blow-touch · numbers-against + spent-left`
- Ana had trained in archery. The goblin's blow took her. There were two goblins, which was one too many; she had nothing more to give.  
  `skill-trained · blow-took · numbers-were + spent-with-nothing`
- Ana was good at archery. The goblin that killed her was close enough to touch. There had been two of them, and she had been tired a while.  
  `skill-good · blow-touch · numbers-had-been + spent-while`
- Ana could put an arrow wherever she liked. The goblin's blow did for her. There were two goblins, which was one too many; she had nothing left.  
  `skill-arrow · blow-did-for · numbers-were + spent-left`
- Ana could put an arrow wherever she liked. The goblin's blow did for her. There had been two of them, and she had been tired a while.  
  `skill-arrow · blow-did-for · numbers-had-been + spent-while`

### plain (53 of 200)

- The goblin's blow did for Ana on the third floor of the Caves. There it is.  
  `blow-did-for + depth-on-bare · (ornament-there-it-is)`
- The goblin's blow did for Ana on the third floor of the Caves.  
  `blow-did-for + depth-on-bare`
- The goblin's blow did for Ana on the third floor of the Caves. That is the work.  
  `blow-did-for + depth-on-bare · (ornament-the-work)`
- The goblin's blow did for Ana, on the third floor of the Caves. It happens.  
  `blow-did-for + depth-on · (ornament-happens)`
- The goblin's blow did for Ana, on the third floor of the Caves.  
  `blow-did-for + depth-on`
- The goblin's blow did for Ana, on the third floor of the Caves. There it is.  
  `blow-did-for + depth-on · (ornament-there-it-is)`

### slow-decline (75 of 200)

- Ana was out of breath. Two goblins were enough after that. One of them landed the blow.  
  `spent-breath · numbers-after · blow-landed`
- Ana had been tired since well before the third floor of the Caves. Two goblins were enough after that. The last of it was the goblin's blow.  
  `spent-tired + depth-since · numbers-after · blow-last`
- Ana had nothing left by then. That is how two goblins happen. The last of it was the goblin's blow, in the end.  
  `spent-nothing · numbers-how · blow-last · (ornament-in-the-end)`
- Ana had nothing left by then. Then two goblins were enough. The last of it was the goblin's blow.  
  `spent-nothing · numbers-enough · blow-last`
- Ana had used up what she had. That is how two goblins happen. One of them landed the blow.  
  `spent-used · numbers-how · blow-landed`
- By the end Ana had nothing to spend. That is how two goblins happen. The last of it was the goblin's blow.  
  `spent-empty · numbers-how · blow-last`

## bare

Facts: Blow 40.

Angles that fit: plain 40.

Ornaments: 48 of 200 tellings.

### plain (200 of 200)

- The rat's bite did for Ana.  
  `blow-did-for`
- Ana died to the rat's bite.  
  `blow-died-to`
- The rat's bite did for Ana, in the end.  
  `blow-did-for · (ornament-in-the-end)`
- The rat's bite did for Ana, as it turned out.  
  `blow-did-for · (ornament-turned-out)`
- The rat's bite took Ana.  
  `blow-took`
- The rat's bite did for Ana. It happens.  
  `blow-did-for · (ornament-happens)`

## rich

Facts: Blow 60, Numbers 70, Spent 80, JustWoken 70, BadLuck 55, Depth 110, Skill 32, Hurt 65, Worn 80, NoBigBlow 50, Nearly 70, Stayed 80, Beyond 80.

Angles that fit: slow-decline 50, overreach 80, swarmed 70, robbed 55, stayed 80, unready 70, plain 40.

Ornaments: 33 of 200 tellings.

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
- Nobody before Oren had gone further into the Caves. He was already hurt when it began, and he had nothing left. The goblin brute landed the blow, for what that was worth.  
  `depth-further · hurt-already + spent-left · blow-landed · (ornament-worth)`

### plain (19 of 200)

- The goblin brute's blow did for Oren on the fifth floor of the Caves.  
  `blow-did-for + depth-on-bare`
- The goblin brute's blow did for Oren, on the fifth floor of the Caves.  
  `blow-did-for + depth-on`
- Oren died to the goblin brute's blow on the fifth floor of the Caves.  
  `blow-died-to + depth-on-bare`
- The goblin brute's blow did for Oren in the Caves, on the fifth floor.  
  `blow-did-for + depth-in-on`
- The goblin brute killed Oren, on the fifth floor of the Caves.  
  `blow-killed + depth-on`
- Oren died to the goblin brute's blow in the Caves, on the fifth floor.  
  `blow-died-to + depth-in-on`

### robbed (36 of 200)

- One more blow would have done it, and what should have landed had missed. It was the fifth floor of the Caves. The goblin brute's blow was the end of it, all the same.  
  `nearly-one-more + badluck-missing · depth-floor · blow-end · (ornament-all-the-same)`
- Oren had all but won; what should have landed had missed. He had gone down to the fifth floor of the Caves. The last of it was the goblin brute's blow, for what that was worth.  
  `nearly-all-but + badluck-missing · depth-down · blow-last · (ornament-worth)`
- Oren had all but won, and what should have landed had missed. He got as far as the fifth floor of the Caves. The last of it was the goblin brute's blow.  
  `nearly-all-but + badluck-missing · depth-far · blow-last`
- Oren had all but won, and the easy ones had missed. He got as far as the fifth floor of the Caves. The last of it was the goblin brute's blow.  
  `nearly-all-but + badluck-easy · depth-far · blow-last`
- One more blow would have done it; Oren's blows kept going wide. Nobody before him had gone further into the Caves. The last of it was the goblin brute's blow.  
  `nearly-one-more + badluck-going-wide · depth-further · blow-last`
- One more blow would have done it, and Oren's blows kept going wide. He had gone down to the fifth floor of the Caves. Then the goblin brute's blow, and that was all.  
  `nearly-one-more + badluck-going-wide · depth-down · blow-all`

### slow-decline (24 of 200)

- Oren was out of breath, and nobody before him had gone so deep. He had been worn down for a long time. The goblin brute landed the blow.  
  `spent-breath + depth-deeper · worn-down · blow-landed`
- Oren had nothing left by then, and nobody before him had gone so deep. He had been worn thin. The goblin brute's blow finished it.  
  `spent-nothing + depth-deeper · worn-thin · blow-finished`
- Oren had been tired since well before the fifth floor of the Caves. He had been worn down for a long time. The goblin brute's blow finished it, all the same.  
  `spent-tired + depth-since · worn-down · blow-finished · (ornament-all-the-same)`
- Oren had been tired; he had come down to the fifth floor of the Caves. He had been worn thin. The goblin brute's blow was the end of it.  
  `spent-tired + depth-came-down · worn-thin · blow-end`
- Oren had nothing left by then, and nobody before him had gone so deep. He had been worn down for a long time. The goblin brute's blow finished it.  
  `spent-nothing + depth-deeper · worn-down · blow-finished`
- Oren had gone too long without sleep, and nobody before him had gone so deep. He had been wearing out long before this fight. The goblin brute landed the blow.  
  `spent-sleep + depth-deeper · worn-since · blow-landed`

### stayed (29 of 200)

- Oren could have left, and did not; he was already hurt. He got as far as the fifth floor of the Caves. The goblin brute's blow finished it.  
  `stayed-left + hurt-was · depth-far · blow-finished`
- Oren stayed when he could have gone, and he had been hurt before it began. He got as far as the fifth floor of the Caves. The last of it was the goblin brute's blow, in the end.  
  `stayed-gone + hurt-before · depth-far · blow-last · (ornament-in-the-end)`
- Oren could have left, and did not; he was already hurt. Nobody before him had gone further into the Caves. Then the goblin brute's blow, and that was all.  
  `stayed-left + hurt-was · depth-further · blow-all`
- Oren could have left, and did not; he had not healed from the last one. He got as far as the fifth floor of the Caves. Then the goblin brute's blow, and that was all.  
  `stayed-left + hurt-healed · depth-far · blow-all`
- There was a way out, and Oren stayed; he was already hurt. He got as far as the fifth floor of the Caves. The last of it was the goblin brute's blow.  
  `stayed-way-out + hurt-was · depth-far · blow-last`
- Oren could have left, and did not; he had not healed from the last one. He got as far as the fifth floor of the Caves. The last of it was the goblin brute's blow.  
  `stayed-left + hurt-healed · depth-far · blow-last`

### swarmed (24 of 200)

- It was three goblin brutes against one. The goblin brute's blow did for Oren; he had nothing more to give. He got as far as the fifth floor of the Caves.  
  `numbers-against · blow-did-for + spent-with-nothing · depth-far`
- It was three goblin brutes against one. The goblin brute's blow took Oren, and he had nothing more to give. Nobody before him had gone further into the Caves.  
  `numbers-against · blow-took + spent-with-nothing · depth-further`
- It was three goblin brutes against one. Oren died to the goblin brute's blow; he had been tired a while. Nobody before him had gone further into the Caves, as it turned out.  
  `numbers-against · blow-died-to + spent-while · depth-further · (ornament-turned-out)`
- It was three goblin brutes against one. The goblin brute killed Oren, and he had been tired a while. He got as far as the fifth floor of the Caves.  
  `numbers-against · blow-killed + spent-while · depth-far`
- Three goblin brutes came at Oren together. The goblin brute's blow did for him, and he had been tired a while. He got as far as the fifth floor of the Caves.  
  `numbers-together · blow-did-for + spent-while · depth-far`
- There had been three of them. The goblin brute killed Oren, and he had nothing more to give. He had gone down to the fifth floor of the Caves.  
  `numbers-had-been · blow-killed + spent-with-nothing · depth-down`

### unready (32 of 200)

- Oren was barely awake. The goblin brute's blow took him, and he had nothing more to give. Nobody before him had gone further into the Caves, in the end.  
  `woken-barely · blow-took + spent-with-nothing · depth-further · (ornament-in-the-end)`
- Oren had only just woken. The goblin brute's blow took him; he had been tired a while. He got as far as the fifth floor of the Caves.  
  `woken-just · blow-took + spent-while · depth-far`
- Oren was barely awake. The goblin brute's blow took him, and he had nothing left. He had gone down to the fifth floor of the Caves.  
  `woken-barely · blow-took + spent-left · depth-down`
- Oren was barely awake. The goblin brute's blow took him, and he had been tired a while. He got as far as the fifth floor of the Caves.  
  `woken-barely · blow-took + spent-while · depth-far`
- It came as Oren woke. The goblin brute's blow took him, and he had nothing more to give. He got as far as the fifth floor of the Caves, in the end.  
  `woken-as · blow-took + spent-with-nothing · depth-far · (ornament-in-the-end)`
- It came as Oren woke. He died to the goblin brute's blow, and he had nothing more to give. He had gone down to the fifth floor of the Caves, as it turned out.  
  `woken-as · blow-died-to + spent-with-nothing · depth-down · (ornament-turned-out)`

## sleeper

Facts: Blow 70, Numbers 50, Asleep 90, Depth 30, Skill 24, Quick 60.

Angles that fit: unready 90, plain 40.

Ornaments: 18 of 200 tellings.

### plain (71 of 200)

- The wolf's bite did for Tova on the second floor of the Caves. There it is.  
  `blow-did-for + depth-on-bare · (ornament-there-it-is)`
- The wolf's bite did for Tova on the second floor of the Caves.  
  `blow-did-for + depth-on-bare`
- The wolf's bite did for Tova on the second floor of the Caves. That is the work.  
  `blow-did-for + depth-on-bare · (ornament-the-work)`
- The wolf's bite did for Tova, on the second floor of the Caves.  
  `blow-did-for + depth-on`
- The wolf's bite did for Tova, on the second floor of the Caves. It happens.  
  `blow-did-for + depth-on · (ornament-happens)`
- The wolf killed Tova on the second floor of the Caves, in the end.  
  `blow-killed + depth-on-bare · (ornament-in-the-end)`

### unready (129 of 200)

- Tova never woke up for it. The wolf's bite did for them; the wolf was not alone. It was over fast.  
  `asleep-never-woke · blow-did-for + numbers-not-alone · quick-fast-a`
- It came while Tova slept. They died to the wolf's bite, and two wolves were on Tova. It was over quickly.  
  `asleep-slept · blow-died-to + numbers-among · quick-p`
- It came while Tova slept. They died to the wolf's bite; there were two of them. It was over fast.  
  `asleep-slept · blow-died-to + numbers-of-them · quick-fast-a`
- Tova never woke up for it. The wolf's bite took them; the wolf was not alone. It did not take long.  
  `asleep-never-woke · blow-took + numbers-not-alone · quick-long-a`
- It came while Tova slept. The wolf's bite did for them, and there were two of them. It did not take long.  
  `asleep-slept · blow-did-for + numbers-of-them · quick-long-a`
- It came while Tova slept. The wolf's bite did for them; two wolves were on Tova. It was over fast.  
  `asleep-slept · blow-did-for + numbers-among · quick-fast-a`

## faller

Facts: Blow 90, Fled 60, OwnDoing 80, Depth 110, Skill 26.

Angles that fit: caught 60, own-doing 80, plain 40.

Ornaments: 36 of 200 tellings.

### caught (67 of 200)

- Bek had been getting away; he had done it to himself. It was the fourth floor of the Caves. The chasm took him, in the end.  
  `fled-getting-away + own-to-themselves · depth-floor · blow-chasm-took · (ornament-in-the-end)`
- Bek ran, and not far enough; he had done it to himself. Nobody before him had gone further into the Caves. In the end he fell into the chasm.  
  `fled-not-far + own-to-themselves · depth-further · blow-in-the-end`
- Bek ran, and no creature struck the last blow. It was the fourth floor of the Caves. In the end he fell into the chasm, all the same.  
  `fled-ran + own-last-blow · depth-floor · blow-in-the-end · (ornament-all-the-same)`
- Bek ran; no creature struck the last blow. It was the fourth floor of the Caves. In the end he fell into the chasm.  
  `fled-ran + own-last-blow · depth-floor · blow-in-the-end`
- Bek ran, and it was his own doing. It was the fourth floor of the Caves. The chasm took him.  
  `fled-ran + own-own · depth-floor · blow-chasm-took`
- Bek had turned to run, and he had done it to himself. It was the fourth floor of the Caves. The chasm took him, for what that was worth.  
  `fled-turned + own-to-themselves · depth-floor · blow-chasm-took · (ornament-worth)`

### own-doing (84 of 200)

- Bek went into the chasm and did not come out; he had turned to run. Nothing struck him; he brought it on himself; nobody before him had gone so deep.  
  `blow-went-in + fled-running-p · own-nothing-struck + depth-deeper`
- Bek fell into the chasm, and he had been running. It was his own doing; nobody before him had gone so deep.  
  `blow-fell + fled-running · own-doing-was + depth-deeper`
- Bek fell into the chasm, and he had turned to run. No creature had a hand in it; nobody before him had gone so deep. That is the work.  
  `blow-fell + fled-running-p · own-no-creature + depth-deeper · (ornament-the-work)`
- Bek fell into the chasm; he had turned to run. No creature killed him; he did it to himself, as it turned out.  
  `blow-fell + fled-running-p · own-himself · (ornament-turned-out)`
- Bek fell, and the fall killed him; he had turned to run. It was his own doing; nobody before him had gone so deep.  
  `blow-fall-killed + fled-running-p · own-doing-was + depth-deeper`
- Bek went into the chasm and did not come out; he had turned to run. No creature had a hand in it, and nobody before him had gone so deep.  
  `blow-went-in + fled-running-p · own-no-creature + depth-deeper`

### plain (49 of 200)

- Bek fell into the chasm on the fourth floor of the Caves. There it is.  
  `blow-fell + depth-on-bare · (ornament-there-it-is)`
- Bek fell into the chasm on the fourth floor of the Caves.  
  `blow-fell + depth-on-bare`
- Bek fell into the chasm in the Caves, on the fourth floor.  
  `blow-fell + depth-in-on`
- Bek fell into the chasm, on the fourth floor of the Caves.  
  `blow-fell + depth-on`
- The chasm was deep enough to kill Bek on the fourth floor of the Caves.  
  `blow-chasm-deep + depth-on-bare`
- Bek went into the chasm and did not come out. Nobody before him had gone so deep.  
  `blow-went-in · depth-deeper`

