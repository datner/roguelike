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

Facts the teller knows: Blow 41, Numbers 50, Spent 65, OutOfReach 60, Depth 35, Skill 30, Favoured 60, Worn 50, NoBigBlow 50.

Angles that fit: ironic 60, slow-decline 50.

Ornaments: 24 of 200 tellings.

### ironic (106 of 200)

- Ana had trained in shooting arrows. She died to the goblin's blow. There were two goblins, which was one too many, and she had nothing left.  
  `skill-trained · blow-died-to · numbers-were + spent-left`
- Ana had trained in shooting arrows. The goblin that killed her was close enough to touch. It was two goblins against one; she had nothing left.  
  `skill-trained · blow-touch · numbers-against + spent-left`
- Ana could put an arrow wherever she liked. The goblin that killed her was close enough to touch. There were two goblins, which was one too many; she had nothing more to give.  
  `skill-arrow · blow-touch · numbers-were + spent-with-nothing`
- Ana had trained in shooting arrows. The goblin's blow took her. There were two goblins, which was one too many; she had nothing more to give.  
  `skill-trained · blow-took · numbers-were + spent-with-nothing`
- Ana was good at shooting arrows. The goblin that killed her was close enough to touch. There had been two of them, and she had been tired a while.  
  `skill-good · blow-touch · numbers-had-been + spent-while`
- Ana could put an arrow wherever she liked. The goblin's blow was the death of her. There were two goblins, which was one too many; she had nothing left.  
  `skill-arrow · blow-death-of · numbers-were + spent-left`

### slow-decline (94 of 200)

- Ana had been tired since well before the third floor of the Caves. Two goblins were enough after that. One of them landed the blow.  
  `spent-tired + depth-since · numbers-after · blow-landed`
- Ana had been tired since well before the third floor of the Caves. That is how two goblins happen. The last of it was the goblin's blow.  
  `spent-tired + depth-since · numbers-how · blow-last`
- Ana had been tired since well before the third floor of the Caves. Then two goblins were enough. The last of it was the goblin's blow.  
  `spent-tired + depth-since · numbers-enough · blow-last`
- Ana was out of breath. Two goblins were enough after that. One of them landed the blow.  
  `spent-breath · numbers-after · blow-landed`
- Ana had been tired since well before the third floor of the Caves. Then two goblins were enough. One of them landed the blow.  
  `spent-tired + depth-since · numbers-enough · blow-landed`
- Ana had been tired since well before the third floor of the Caves. Tired is how two goblins happen. One of them landed the blow, all the same.  
  `spent-tired + depth-since · numbers-tired · blow-landed · (ornament-all-the-same)`

## bare

Facts the teller knows: Blow 40.

Angles that fit: plain 40.

Ornaments: 48 of 200 tellings.

### plain (200 of 200)

- The rat's bite was the death of Ana.  
  `blow-death-of`
- Ana died to the rat's bite.  
  `blow-died-to`
- The rat's bite was the death of Ana, in the end.  
  `blow-death-of · (ornament-in-the-end)`
- The rat's bite was the death of Ana, as it turned out.  
  `blow-death-of · (ornament-turned-out)`
- The rat's bite took Ana.  
  `blow-took`
- The rat's bite was the death of Ana. It happens.  
  `blow-death-of · (ornament-happens)`

## rich

Facts the teller knows: Blow 60, Numbers 70, Spent 80, JustWoken 70, BadLuck 55, Depth 110, Skill 32, Hurt 65, Worn 80, NoBigBlow 50, Nearly 70, Stayed 80, Beyond 80.

Angles that fit: slow-decline 50, overreach 80, swarmed 70, robbed 55, stayed 80, unready 70.

Ornaments: 36 of 200 tellings.

### overreach (34 of 200)

- Oren got as far as the fifth floor of the Caves. He went into it already bleeding, and he had nothing left. The goblin brute's blow finished it.  
  `depth-far · hurt-bleeding + spent-left · blow-finished`
- Nobody before Oren had gone further into the Caves. He was already hurt when it began; he had nothing more to give. The goblin brute's blow finished it.  
  `depth-further · hurt-already + spent-with-nothing · blow-finished`
- Oren had gone down to the fifth floor of the Caves. He was already hurt when it began, and he had nothing left. The goblin brute landed the blow.  
  `depth-down · hurt-already + spent-left · blow-landed`
- It was the fifth floor of the Caves. Oren had carried the last fight into this one; he had nothing left. The last of it was the goblin brute's blow.  
  `depth-floor · hurt-carried + spent-left · blow-last`
- Nobody before Oren had gone further into the Caves. He had carried the last fight into this one, and he had nothing left. The goblin brute's blow was the end of it, in the end.  
  `depth-further · hurt-carried + spent-left · blow-end · (ornament-in-the-end)`
- Oren had gone down to the fifth floor of the Caves. He was already hurt when it began; he had nothing left. The last of it was the goblin brute's blow.  
  `depth-down · hurt-already + spent-left · blow-last`

### robbed (32 of 200)

- One more blow would have done it, and what should have landed had missed. It was the fifth floor of the Caves. The goblin brute's blow was the end of it, all the same.  
  `nearly-one-more + badluck-missing · depth-floor · blow-end · (ornament-all-the-same)`
- Oren had all but won; what should have landed had missed. He had gone down to the fifth floor of the Caves. The last of it was the goblin brute's blow, for what that was worth.  
  `nearly-all-but + badluck-missing · depth-down · blow-last · (ornament-worth)`
- Oren had all but won, and the easy ones had missed. He got as far as the fifth floor of the Caves. The last of it was the goblin brute's blow.  
  `nearly-all-but + badluck-easy · depth-far · blow-last`
- One more blow would have done it, and Oren's blows kept going wide. He had gone down to the fifth floor of the Caves. Then the goblin brute's blow, and that was all.  
  `nearly-one-more + badluck-going-wide · depth-down · blow-all`
- Oren had all but won, and what should have landed had missed. He had gone down to the fifth floor of the Caves. The goblin brute's blow was the end of it.  
  `nearly-all-but + badluck-missing · depth-down · blow-end`
- One more blow would have done it; what should have landed had missed. Oren had gone down to the fifth floor of the Caves. The goblin brute's blow was the end of it.  
  `nearly-one-more + badluck-missing · depth-down · blow-end`

### slow-decline (28 of 200)

- Oren was out of breath, and nobody before him had gone so deep. He had been worn down for a long time. The goblin brute landed the blow.  
  `spent-breath + depth-deeper · worn-down · blow-landed`
- Oren had nothing left by then, and nobody before him had gone so deep. He had been worn thin. The goblin brute's blow finished it.  
  `spent-nothing + depth-deeper · worn-thin · blow-finished`
- Oren had been tired since well before the fifth floor of the Caves. He had been worn down for a long time. The goblin brute's blow finished it.  
  `spent-tired + depth-since · worn-down · blow-finished`
- Oren had been tired; he had come down to the fifth floor of the Caves. He had been worn thin. The goblin brute's blow was the end of it.  
  `spent-tired + depth-came-down · worn-thin · blow-end`
- Oren had nothing left by then, and nobody before him had gone so deep. He had been wearing out long before this fight. The last of it was the goblin brute's blow, for what that was worth.  
  `spent-nothing + depth-deeper · worn-since · blow-last · (ornament-worth)`
- Oren had nothing left by then, and nobody before him had gone so deep. He had been worn down for a long time. The goblin brute's blow finished it.  
  `spent-nothing + depth-deeper · worn-down · blow-finished`

### stayed (38 of 200)

- Oren could have left, and did not; he was already hurt. He got as far as the fifth floor of the Caves. The goblin brute's blow finished it.  
  `stayed-left + hurt-was · depth-far · blow-finished`
- Oren stayed when he could have gone, and he had been hurt before it began. He got as far as the fifth floor of the Caves. The last of it was the goblin brute's blow, in the end.  
  `stayed-gone + hurt-before · depth-far · blow-last · (ornament-in-the-end)`
- Oren could have left, and did not; he had not healed from the last one. Nobody before him had gone further into the Caves. The goblin brute's blow finished it.  
  `stayed-left + hurt-healed · depth-further · blow-finished`
- Oren had room to go and stayed; he had not healed from the last one. He had gone down to the fifth floor of the Caves. The last of it was the goblin brute's blow.  
  `stayed-room + hurt-healed · depth-down · blow-last`
- Oren could have left, and did not; he was already hurt. Nobody before him had gone further into the Caves. Then the goblin brute's blow, and that was all.  
  `stayed-left + hurt-was · depth-further · blow-all`
- Oren could have left, and did not; he had not healed from the last one. He got as far as the fifth floor of the Caves. Then the goblin brute's blow, and that was all.  
  `stayed-left + hurt-healed · depth-far · blow-all`

### swarmed (34 of 200)

- It was three goblin brutes against one. The goblin brute's blow was the death of Oren; he had nothing more to give. He got as far as the fifth floor of the Caves.  
  `numbers-against · blow-death-of + spent-with-nothing · depth-far`
- Three goblin brutes came at Oren together. The goblin brute's blow was the death of him; he had been tired a while. It was the fifth floor of the Caves.  
  `numbers-together · blow-death-of + spent-while · depth-floor`
- It was three goblin brutes against one. The goblin brute's blow took Oren, and he had nothing more to give. Nobody before him had gone further into the Caves.  
  `numbers-against · blow-took + spent-with-nothing · depth-further`
- There had been three of them. The goblin brute's blow was the death of Oren; he had nothing left. He had gone down to the fifth floor of the Caves.  
  `numbers-had-been · blow-death-of + spent-left · depth-down`
- It was three goblin brutes against one. Oren died to the goblin brute's blow; he had been tired a while. Nobody before him had gone further into the Caves, all the same.  
  `numbers-against · blow-died-to + spent-while · depth-further · (ornament-all-the-same)`
- Three goblin brutes came at Oren together. The goblin brute killed him; he had been tired a while. Nobody before him had gone further into the Caves, as it turned out.  
  `numbers-together · blow-killed + spent-while · depth-further · (ornament-turned-out)`

### unready (34 of 200)

- Oren was barely awake. The goblin brute's blow took him, and he had nothing more to give. Nobody before him had gone further into the Caves, in the end.  
  `woken-barely · blow-took + spent-with-nothing · depth-further · (ornament-in-the-end)`
- Oren had only just woken. The goblin brute killed him; he had nothing more to give. He had gone down to the fifth floor of the Caves.  
  `woken-just · blow-killed + spent-with-nothing · depth-down`
- Oren had only just woken. The goblin brute's blow took him; he had been tired a while. He got as far as the fifth floor of the Caves.  
  `woken-just · blow-took + spent-while · depth-far`
- Oren was barely awake. The goblin brute's blow took him, and he had nothing left. He had gone down to the fifth floor of the Caves.  
  `woken-barely · blow-took + spent-left · depth-down`
- Oren was barely awake. The goblin brute's blow was the death of him, and he had nothing left. He got as far as the fifth floor of the Caves.  
  `woken-barely · blow-death-of + spent-left · depth-far`
- Oren had only just woken. The goblin brute's blow was the death of him; he had nothing left. He got as far as the fifth floor of the Caves, as it turned out.  
  `woken-just · blow-death-of + spent-left · depth-far · (ornament-turned-out)`

## sleeper

Facts the teller knows: Blow 70, Numbers 50, Asleep 90, Depth 30, Skill 24, Quick 60.

Angles that fit: unready 90.

Ornaments: 0 of 200 tellings.

### unready (200 of 200)

- It came while Tova slept. The wolf's bite took them, and two wolves were on Tova. It was over fast.  
  `asleep-slept · blow-took + numbers-among · quick-fast-a`
- Tova was asleep when it came. The wolf killed them; the wolf was not alone. It did not take long.  
  `asleep-when · blow-killed + numbers-not-alone · quick-long-a`
- Tova never woke up for it. The wolf's bite was the death of them; the wolf was not alone. It was over fast.  
  `asleep-never-woke · blow-death-of + numbers-not-alone · quick-fast-a`
- It came while Tova slept. They died to the wolf's bite, and two wolves were on Tova. It was over quickly.  
  `asleep-slept · blow-died-to + numbers-among · quick-p`
- Tova was asleep when it came. The wolf's bite took them; there were two of them. It was over quickly.  
  `asleep-when · blow-took + numbers-of-them · quick-p`
- It came while Tova slept. They died to the wolf's bite, and there were two of them. It was over fast.  
  `asleep-slept · blow-died-to + numbers-of-them · quick-fast-a`

## faller

Facts the teller knows: Blow 90, Fled 60, OwnDoing 80, Depth 110, Skill 26.

Angles that fit: caught 60, own-doing 80.

Ornaments: 40 of 200 tellings.

### caught (91 of 200)

- Bek ran, and not far enough; it was his own doing. Nobody before him had gone further into the Caves. In the end he fell into the chasm.  
  `fled-not-far + own-own · depth-further · blow-in-the-end`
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

### own-doing (109 of 200)

- Bek fell into the chasm; he had been running. No creature had a hand in it, and nobody before him had gone so deep.  
  `blow-fell + fled-running · own-no-creature + depth-deeper`
- Bek fell into the chasm, and he had turned to run. Nothing struck him; he brought it on himself; nobody before him had gone so deep.  
  `blow-fell + fled-running-p · own-nothing-struck + depth-deeper`
- Bek fell into the chasm, and he had turned to run. No creature had a hand in it, and nobody before him had gone so deep.  
  `blow-fell + fled-running-p · own-no-creature + depth-deeper`
- Bek fell into the chasm, and he had been running. It was his own doing; nobody before him had gone so deep.  
  `blow-fell + fled-running · own-doing-was + depth-deeper`
- Bek fell into the chasm, and he had turned to run. No creature had a hand in it; nobody before him had gone so deep. There it is.  
  `blow-fell + fled-running-p · own-no-creature + depth-deeper · (ornament-there-it-is)`
- Bek fell into the chasm; he had turned to run. Nothing struck him; he brought it on himself.  
  `blow-fell + fled-running-p · own-nothing-struck`

## bleeder

Facts the teller knows: Blow 60, Numbers 50, Depth 30, Skill 26, Hurt 60.

Angles that fit: plain 40.

Ornaments: 42 of 200 tellings.

### plain (200 of 200)

- Ilse bled out on the second floor of the Caves. There it is.  
  `blow-bled-out + depth-on-bare · (ornament-there-it-is)`
- Ilse bled out on the second floor of the Caves.  
  `blow-bled-out + depth-on-bare`
- Ilse lost too much blood in the Caves, on the second floor.  
  `blow-too-much-blood + depth-in-on`
- Ilse bled out from the goblin's cut on the second floor of the Caves. That is the work.  
  `blow-bled-cut + depth-on-bare · (ornament-the-work)`
- Ilse bled out on the second floor of the Caves, in the end.  
  `blow-bled-out + depth-on-bare · (ornament-in-the-end)`
- Ilse bled out, on the second floor of the Caves.  
  `blow-bled-out + depth-on`

# Epitaphs

The ruin of a life that ended below, years ago, told by someone at camp of each temper, with every tic the temper has (a person has up to three).

## ruin, blunt

Facts the teller knows: Skill 30, WentDown 60, NotBack 70, Hearsay 30, Origin 40, Carried 50, Ago 60.

Angles that fit: went-down 60, what-they-had 50, who-says 60.

Tics: tic-blunt-all, tic-blunt-nothing-more, tic-blunt-anyway, tic-blunt-there.

Ornaments: 29 of 200 tellings.

### went-down (131 of 200)

- Ana went down. The place kept her.  
  `went-down-bare · not-back-place-kept`
- Ana went down. Nobody saw her again.  
  `went-down-bare · not-back-nobody-saw`
- Ana went down into the Caves one morning. She did not come back.  
  `went-down-one-morning · not-back-did-not`
- Ana went down. She did not come back.  
  `went-down-bare · not-back-did-not`
- Ana took the rope down into the Caves. She never came back up.  
  `went-down-took-the-rope · not-back-never-came-up`
- Ana took the rope down into the Caves. The place kept her.  
  `went-down-took-the-rope · not-back-place-kept`

### what-they-had (33 of 200)

- Ana knew a bow and arrow better than most of us; she was a wanderer. She went down like the others. She did not come back, anyway.  
  `skill-person-better-than-most + origin-was · went-down-aside-others · not-back-did-not · (tic-blunt-anyway)`
- Ana could handle herself, and she came here as a wanderer. She had gone down into the Caves. The place kept her.  
  `skill-person-handle + origin-came-as · went-down-aside-had-gone · not-back-place-kept`
- Ana knew a bow and arrow better than most of us; she was a wanderer. She had gone down into the Caves. We waited, and she did not come back.  
  `skill-person-better-than-most + origin-was · went-down-aside-had-gone · not-back-waited`
- Ana could handle herself, and she came as a wanderer, like so many. She had gone down into the Caves. She did not come back.  
  `skill-person-handle + origin-so-many · went-down-aside-had-gone · not-back-did-not`
- Ana knew a bow and arrow better than most of us; she was a wanderer. She had gone down into the Caves. The place kept her.  
  `skill-person-better-than-most + origin-was · went-down-aside-had-gone · not-back-place-kept`
- Ana knew a bow and arrow better than most of us; she was a wanderer. She had gone down into the Caves. She did not come back.  
  `skill-person-better-than-most + origin-was · went-down-aside-had-gone · not-back-did-not`

### who-says (36 of 200)

- It has been years now. I said the words over Ana before she went down, and nobody saw her again. I never saw it myself.  
  `ago-it-has-been · went-down-said-the-words + not-back-aside-nobody · hearsay-never-saw`
- That was years ago. Ana took the rope down into the Caves, and she never came back. I never saw it myself.  
  `ago-that-was · went-down-took-the-rope + not-back-aside · hearsay-never-saw`
- Years ago, this was. Ana went down into the Caves, like the rest of them; nobody saw her again. So they say.  
  `ago-this-was · went-down-like-the-rest + not-back-aside-nobody · hearsay-so-they-say`
- Years ago, this was. Ana went down into the Caves one morning, and nobody saw her again. Or so the story goes.  
  `ago-this-was · went-down-one-morning + not-back-aside-nobody · hearsay-story-goes`
- It has been years now. Ana went down into the Caves one morning, and she did not come back up. I never saw it myself.  
  `ago-it-has-been · went-down-one-morning + not-back-aside-up · hearsay-never-saw`
- Years back. Ana went down into the Caves one morning, and she did not come back up. The rest is not ours to know, anyway.  
  `ago-back · went-down-one-morning + not-back-aside-up · hearsay-not-ours · (tic-blunt-anyway)`

## ruin, fond

Facts the teller knows: Skill 30, WentDown 60, NotBack 70, Hearsay 30, Origin 40, Carried 50, Ago 60.

Angles that fit: went-down 60, what-they-had 50, who-says 60.

Tics: tic-fond-liked, tic-fond-poor-thing, tic-fond-shame, tic-fond-miss.

Ornaments: 17 of 200 tellings.

### went-down (40 of 200)

- Ana took the rope down into the Caves. Nobody saw her again.  
  `went-down-took-the-rope · not-back-nobody-saw`
- Ana went down into the Caves one morning. She was not back by dark, or after.  
  `went-down-one-morning · not-back-not-by-dark`
- Ana went down into the Caves one morning. She did not come back.  
  `went-down-one-morning · not-back-did-not`
- Ana took the rope down into the Caves. We waited, and she did not come back. We miss that one.  
  `went-down-took-the-rope · not-back-waited · (tic-fond-miss)`
- Ana went down into the Caves. She was not back by dark, or after. It was a shame.  
  `went-down-into · not-back-not-by-dark · (tic-fond-shame)`
- Ana went down into the Caves. She was not back by dark, or after.  
  `went-down-into · not-back-not-by-dark`

### what-they-had (104 of 200)

- Ana had a gift for shooting arrows; she had come to us as a wanderer. She had gone down into the Caves. She was not back by dark, or after.  
  `skill-person-gift + origin-had-come · went-down-aside-had-gone · not-back-not-by-dark`
- Ana knew a bow and arrow better than most of us; she was a wanderer. She had gone down into the Caves. We waited, and she did not come back.  
  `skill-person-better-than-most + origin-was · went-down-aside-had-gone · not-back-waited`
- Ana knew a bow and arrow better than most of us; she was a wanderer. She went down like the others. We waited, and she did not come back.  
  `skill-person-better-than-most + origin-was · went-down-aside-others · not-back-waited`
- Ana had a gift for shooting arrows; she had come to us as a wanderer. She went down like the others. The place kept her.  
  `skill-person-gift + origin-had-come · went-down-aside-others · not-back-place-kept`
- Ana knew a bow and arrow better than most of us; she was a wanderer. She went down into the Caves. The place kept her.  
  `skill-person-better-than-most + origin-was · went-down-aside · not-back-place-kept`
- Ana knew a bow and arrow better than most of us; she was a wanderer. She went down into the Caves. She did not come back.  
  `skill-person-better-than-most + origin-was · went-down-aside · not-back-did-not`

### who-says (56 of 200)

- It has been years now. Ana went down into the Caves, and she never came back. That is how it was told to me, anyway.  
  `ago-it-has-been · went-down-into + not-back-aside · hearsay-told-to-me`
- It has been years now. I said the words over Ana before she went down, and nobody saw her again. That is how it was told to me, anyway.  
  `ago-it-has-been · went-down-said-the-words + not-back-aside-nobody · hearsay-told-to-me`
- That was years ago. Ana went down into the Caves, like the rest of them. I had it from the others.  
  `ago-that-was · went-down-like-the-rest · hearsay-from-the-others`
- It has been years now. Ana went down into the Caves one morning; nobody saw her again. So they say.  
  `ago-it-has-been · went-down-one-morning + not-back-aside-nobody · hearsay-so-they-say`
- It has been years now. Ana went down into the Caves one morning, and nobody saw her again. Or so the story goes.  
  `ago-it-has-been · went-down-one-morning + not-back-aside-nobody · hearsay-story-goes`
- It has been years now. Ana went down into the Caves, like the rest of them; nobody saw her again. I never saw it myself.  
  `ago-it-has-been · went-down-like-the-rest + not-back-aside-nobody · hearsay-never-saw`

## ruin, bitter

Facts the teller knows: Skill 30, WentDown 60, NotBack 70, Hearsay 30, Origin 40, Carried 50, Ago 60.

Angles that fit: went-down 60, what-they-had 50, who-says 60.

Tics: tic-bitter-most-dont, tic-bitter-nobody-learns, tic-bitter-same, tic-bitter-why.

Ornaments: 24 of 200 tellings.

### went-down (97 of 200)

- Ana went down. The place kept her.  
  `went-down-bare · not-back-place-kept`
- Ana took the rope down into the Caves. Nobody saw her again.  
  `went-down-took-the-rope · not-back-nobody-saw`
- Ana went down into the Caves one morning. She did not come back.  
  `went-down-one-morning · not-back-did-not`
- Ana went down. She did not come back.  
  `went-down-bare · not-back-did-not`
- Ana went down into the Caves, like the rest of them. She never came back up.  
  `went-down-like-the-rest · not-back-never-came-up`
- Ana went down into the Caves one morning. She was not back by dark, or after.  
  `went-down-one-morning · not-back-not-by-dark`

### what-they-had (27 of 200)

- Ana was good at shooting arrows, for what good it did; she was a wanderer. She went down like the others. She did not come back.  
  `skill-person-much-good + origin-was · went-down-aside-others · not-back-did-not`
- Ana had a gift for shooting arrows; she came as a wanderer, like so many. She went down like the others. We waited, and she did not come back, same as ever.  
  `skill-person-gift + origin-so-many · went-down-aside-others · not-back-waited · (tic-bitter-same)`
- Ana knew a bow and arrow better than most of us; she was a wanderer. She had gone down into the Caves. We waited, and she did not come back.  
  `skill-person-better-than-most + origin-was · went-down-aside-had-gone · not-back-waited`
- Ana was handy with a bow and arrow; she was a wanderer. She went down like the others. We waited, and she did not come back.  
  `skill-person-handy + origin-was · went-down-aside-others · not-back-waited`
- Ana knew a bow and arrow better than most of us; she was a wanderer. She went down into the Caves. She never came back, and most don't.  
  `skill-person-better-than-most + origin-was · went-down-aside · not-back-most-dont`
- Ana knew a bow and arrow better than most of us; she was a wanderer. She went down like the others. We waited, and she did not come back.  
  `skill-person-better-than-most + origin-was · went-down-aside-others · not-back-waited`

### who-says (76 of 200)

- Years ago, this was. Ana went down into the Caves, and she never came back. Or so the story goes.  
  `ago-this-was · went-down-into + not-back-aside · hearsay-story-goes`
- It has been years now. I said the words over Ana before she went down, and nobody saw her again. Or so the story goes.  
  `ago-it-has-been · went-down-said-the-words + not-back-aside-nobody · hearsay-story-goes`
- That was years ago. Ana went down into the Caves, like the rest of them. Or so the story goes.  
  `ago-that-was · went-down-like-the-rest · hearsay-story-goes`
- Years ago, this was. Ana went down into the Caves one morning, and she never came back. Or so the story goes.  
  `ago-this-was · went-down-one-morning + not-back-aside · hearsay-story-goes`
- Years ago, this was. Ana went down into the Caves, like the rest of them; nobody saw her again. That is what I was told.  
  `ago-this-was · went-down-like-the-rest + not-back-aside-nobody · hearsay-told`
- Years ago, this was. Ana went down into the Caves, like the rest of them; she never came back. Or so the story goes.  
  `ago-this-was · went-down-like-the-rest + not-back-aside · hearsay-story-goes`

## ruin, pious

Facts the teller knows: Skill 30, WentDown 60, NotBack 70, Hearsay 30, Origin 40, Carried 50, Ago 60.

Angles that fit: went-down 60, what-they-had 50, who-says 60.

Tics: tic-pious-keeps, tic-pious-quiet, tic-pious-light.

Ornaments: 10 of 200 tellings.

### went-down (49 of 200)

- Ana went down. Nobody saw her again.  
  `went-down-bare · not-back-nobody-saw`
- I said the words over Ana before she went down. She did not come back.  
  `went-down-said-the-words · not-back-did-not`
- Ana took the rope down into the Caves. She never came back up.  
  `went-down-took-the-rope · not-back-never-came-up`
- Ana went down into the Caves one morning. She was not back by dark, or after.  
  `went-down-one-morning · not-back-not-by-dark`
- Ana went down into the Caves one morning. She did not come back.  
  `went-down-one-morning · not-back-did-not`
- Ana took the rope down into the Caves. She never came back, and most don't. We keep a light for them.  
  `went-down-took-the-rope · not-back-most-dont · (tic-pious-light)`

### what-they-had (39 of 200)

- Ana had a gift for shooting arrows; she came as a wanderer, like so many. She had gone down into the Caves. She was not back by dark, or after.  
  `skill-person-gift + origin-so-many · went-down-aside-had-gone · not-back-not-by-dark`
- Ana was handy with a bow and arrow; she was a wanderer. She went down like the others. We waited, and she did not come back.  
  `skill-person-handy + origin-was · went-down-aside-others · not-back-waited`
- Ana knew a bow and arrow better than most of us; she was a wanderer. She had gone down into the Caves. The place kept her.  
  `skill-person-better-than-most + origin-was · went-down-aside-had-gone · not-back-place-kept`
- Ana had a gift for shooting arrows; she was a wanderer. She had gone down into the Caves. The place kept her.  
  `skill-person-gift + origin-was · went-down-aside-had-gone · not-back-place-kept`
- Ana had a gift for shooting arrows; she had come to us as a wanderer. She had gone down into the Caves. We waited, and she did not come back.  
  `skill-person-gift + origin-had-come · went-down-aside-had-gone · not-back-waited`
- Ana could handle herself; she had come to us as a wanderer. She had gone down into the Caves. Nobody saw her again.  
  `skill-person-handle + origin-had-come · went-down-aside-had-gone · not-back-nobody-saw`

### who-says (112 of 200)

- Years ago, this was. Ana went down into the Caves, and she never came back. The rest is not ours to know.  
  `ago-this-was · went-down-into + not-back-aside · hearsay-not-ours`
- It has been years now. I said the words over Ana before she went down, and nobody saw her again. That is how it was told to me, anyway.  
  `ago-it-has-been · went-down-said-the-words + not-back-aside-nobody · hearsay-told-to-me`
- That was years ago. Ana took the rope down into the Caves, and she never came back. That is how it was told to me, anyway.  
  `ago-that-was · went-down-took-the-rope + not-back-aside · hearsay-told-to-me`
- Years ago, this was. Ana went down into the Caves, and she never came back. Or so the story goes.  
  `ago-this-was · went-down-into + not-back-aside · hearsay-story-goes`
- Years ago, this was. Ana went down into the Caves, like the rest of them; she never came back. I had it from the others.  
  `ago-this-was · went-down-like-the-rest + not-back-aside · hearsay-from-the-others`
- Years ago, this was. Ana went down into the Caves, like the rest of them; nobody saw her again. So they say.  
  `ago-this-was · went-down-like-the-rest + not-back-aside-nobody · hearsay-so-they-say`

## ruin, practical

Facts the teller knows: Skill 30, WentDown 60, NotBack 70, Hearsay 30, Origin 40, Carried 50, Ago 60.

Angles that fit: went-down 60, what-they-had 50, who-says 60.

Tics: tic-practical-long-short, tic-practical-ask-me, tic-practical-somebody, tic-practical-fire.

Ornaments: 16 of 200 tellings.

### went-down (40 of 200)

- Ana took the rope down into the Caves. Nobody saw her again.  
  `went-down-took-the-rope · not-back-nobody-saw`
- Ana went down into the Caves, like the rest of them. She was not back by dark, or after.  
  `went-down-like-the-rest · not-back-not-by-dark`
- Ana went down into the Caves, like the rest of them. We waited, and she did not come back.  
  `went-down-like-the-rest · not-back-waited`
- Ana took the rope down into the Caves. She was not back by dark, or after. The fire's still lit, though.  
  `went-down-took-the-rope · not-back-not-by-dark · (tic-practical-fire)`
- Ana went down into the Caves. She was not back by dark, or after. Somebody had to go.  
  `went-down-into · not-back-not-by-dark · (tic-practical-somebody)`
- Ana went down into the Caves. She was not back by dark, or after.  
  `went-down-into · not-back-not-by-dark`

### what-they-had (82 of 200)

- Ana was handy with a bow and arrow; she was a wanderer. She went down into the Caves. She was not back by dark, or after.  
  `skill-person-handy + origin-was · went-down-aside · not-back-not-by-dark`
- Ana knew a bow and arrow better than most of us; she was a wanderer. She went down like the others. We waited, and she did not come back.  
  `skill-person-better-than-most + origin-was · went-down-aside-others · not-back-waited`
- Ana was handy with a bow and arrow; she was a wanderer. She went down into the Caves. We waited, and she did not come back.  
  `skill-person-handy + origin-was · went-down-aside · not-back-waited`
- Ana was good at shooting arrows, for what good it did. She came here as a wanderer, and she went down into the Caves. We waited, and she did not come back.  
  `skill-person-much-good · origin-came-as + went-down-aside · not-back-waited`
- Ana was good at shooting arrows, for what good it did; she was a wanderer. She went down into the Caves. She did not come back.  
  `skill-person-much-good + origin-was · went-down-aside · not-back-did-not`
- Ana was handy with a bow and arrow; she came here as a wanderer. She went down like the others. We waited, and she did not come back.  
  `skill-person-handy + origin-came-as · went-down-aside-others · not-back-waited`

### who-says (78 of 200)

- Years ago, this was. Ana went down into the Caves, and she never came back. I never saw it myself.  
  `ago-this-was · went-down-into + not-back-aside · hearsay-never-saw`
- It has been years now. I said the words over Ana before she went down, and nobody saw her again. Or so the story goes.  
  `ago-it-has-been · went-down-said-the-words + not-back-aside-nobody · hearsay-story-goes`
- That was years ago. Ana took the rope down into the Caves, and she never came back. Or so the story goes.  
  `ago-that-was · went-down-took-the-rope + not-back-aside · hearsay-story-goes`
- Years ago, this was. Ana went down into the Caves, and she never came back. Or so the story goes.  
  `ago-this-was · went-down-into + not-back-aside · hearsay-story-goes`
- Years ago, this was. Ana went down into the Caves, like the rest of them; nobody saw her again. So they say.  
  `ago-this-was · went-down-like-the-rest + not-back-aside-nobody · hearsay-so-they-say`
- Years ago, this was. Ana went down into the Caves one morning, and nobody saw her again. Or so the story goes.  
  `ago-this-was · went-down-one-morning + not-back-aside-nobody · hearsay-story-goes`

# Lives

The line after a death's account: the `Depth` and `Skill` the account left out, in one sentence, the narrator's ornament bar shared with the account.

## tired archer

A life line after 200 of 200 accounts; 29 with an ornament, 0 of them "for what that was worth".

- Ana was good from a distance.  
  `skill-distance`
- Ana had been getting better at shooting arrows.  
  `skill-better`
- Ana got as far as the third floor of the Caves.  
  `depth-far`
- Ana had gone down to the third floor of the Caves.  
  `depth-down`
- Ana was good at shooting arrows.  
  `skill-good`
- It was the third floor of the Caves, and Ana's aim had been good.  
  `depth-floor + skill-aim`

## bare

A life line after 0 of 200 accounts; 0 with an ornament, 0 of them "for what that was worth".


## rich

A life line after 200 of 200 accounts; 24 with an ornament, 0 of them "for what that was worth".

- Oren was good at swordwork.  
  `skill-good`
- Oren had been getting better at swordwork.  
  `skill-better`
- Oren had trained in swordwork.  
  `skill-trained`
- Oren knew how to fight up close.  
  `skill-close`
- Oren knew how to fight up close, as it turned out.  
  `skill-close · (ornament-turned-out)`
- Oren was good at swordwork, all the same.  
  `skill-good · (ornament-all-the-same)`

## sleeper

A life line after 200 of 200 accounts; 35 with an ornament, 0 of them "for what that was worth".

- It was the second floor of the Caves.  
  `depth-floor`
- Tova got as far as the second floor of the Caves.  
  `depth-far`
- Tova had gone down to the second floor of the Caves.  
  `depth-down`
- Tova had gone down to the second floor of the Caves, all the same.  
  `depth-down · (ornament-all-the-same)`
- It was the second floor of the Caves, as it turned out.  
  `depth-floor · (ornament-turned-out)`
- Tova got as far as the second floor of the Caves, in the end.  
  `depth-far · (ornament-in-the-end)`

## faller

A life line after 200 of 200 accounts; 24 with an ornament, 0 of them "for what that was worth".

- Bek was good at calling fire.  
  `skill-good`
- Bek had been getting better at calling fire.  
  `skill-better`
- Bek had trained in calling fire.  
  `skill-trained`
- Bek knew his spells.  
  `skill-spells`
- It was the fourth floor of the Caves; Bek had been good at calling fire.  
  `depth-floor + skill-good-at-it`
- Bek knew his spells, as it turned out.  
  `skill-spells · (ornament-turned-out)`

## bleeder

A life line after 200 of 200 accounts; 27 with an ornament, 0 of them "for what that was worth".

- Ilse was good at working a dagger.  
  `skill-good`
- Ilse had been getting better at working a dagger.  
  `skill-better`
- Ilse had trained in working a dagger.  
  `skill-trained`
- Ilse knew how to fight up close.  
  `skill-close`
- Ilse knew how to fight up close, as it turned out.  
  `skill-close · (ornament-turned-out)`
- Ilse was good at working a dagger, in the end.  
  `skill-good · (ornament-in-the-end)`

# Disfluency

Spoken by a person who was there (`say`), with their state set; a speaker who is not steady stumbles in about one telling in three, once at most: a number said wrong and put right, a telling that trails off, a word said twice. The narrator and written text never do. 6 of each kind shown, with the plain telling beneath for comparison.

## a shaken speaker

Stumbled: 65 of 200 tellings.

### a word repeated (15 of 200)

- Oren could have left, and did not; he was already hurt, hurt. He got as far as the fifth floor of the Caves. The goblin brute's blow finished it.  
  was: Oren could have left, and did not; he was already hurt. He got as far as the fifth floor of the Caves. The goblin brute's blow finished it.
- Oren could have left, and did not; he was already hurt, hurt. Nobody before him had gone further into the Caves. Then the goblin brute's blow, and that was all.  
  was: Oren could have left, and did not; he was already hurt. Nobody before him had gone further into the Caves. Then the goblin brute's blow, and that was all.
- It came as Oren woke. He died to the goblin brute's blow; he had been tired, tired a while. He had gone down to the fifth floor of the Caves.  
  was: It came as Oren woke. He died to the goblin brute's blow; he had been tired a while. He had gone down to the fifth floor of the Caves.
- Oren stayed when he could have gone; he was already hurt, hurt. Nobody before him had gone further into the Caves. The last of it was the goblin brute's blow.  
  was: Oren stayed when he could have gone; he was already hurt. Nobody before him had gone further into the Caves. The last of it was the goblin brute's blow.
- Oren stayed when he could have gone, and he was already hurt, hurt. It was the fifth floor of the Caves. The goblin brute's blow was the end of it.  
  was: Oren stayed when he could have gone, and he was already hurt. It was the fifth floor of the Caves. The goblin brute's blow was the end of it.
- Oren had gone down to the fifth floor of the Caves. He was already hurt, hurt when it began, and he had nothing left. The goblin brute landed the blow.  
  was: Oren had gone down to the fifth floor of the Caves. He was already hurt when it began, and he had nothing left. The goblin brute landed the blow.

### self-correction (6 of 200)

- It was four, no, three goblin brutes against one. The goblin brute's blow took Oren, and he had nothing more to give. Nobody before him had gone further into the Caves.  
  was: It was three goblin brutes against one. The goblin brute's blow took Oren, and he had nothing more to give. Nobody before him had gone further into the Caves.
- Four, no, three goblin brutes came at Oren together. He died to the goblin brute's blow; he had nothing more to give. He got as far as the fifth floor of the Caves.  
  was: Three goblin brutes came at Oren together. He died to the goblin brute's blow; he had nothing more to give. He got as far as the fifth floor of the Caves.
- Two, no, three goblin brutes came at Oren together. The goblin brute's blow was the death of him; he had nothing left. He had gone down to the fifth floor of the Caves.  
  was: Three goblin brutes came at Oren together. The goblin brute's blow was the death of him; he had nothing left. He had gone down to the fifth floor of the Caves.
- It was two, no, three goblin brutes against one. Oren died to the goblin brute's blow; he had nothing left. It was the fifth floor of the Caves.  
  was: It was three goblin brutes against one. Oren died to the goblin brute's blow; he had nothing left. It was the fifth floor of the Caves.
- Four, no, three goblin brutes came at Oren together. The goblin brute's blow was the death of him; he had nothing left. He got as far as the fifth floor of the Caves.  
  was: Three goblin brutes came at Oren together. The goblin brute's blow was the death of him; he had nothing left. He got as far as the fifth floor of the Caves.
- Four, no, three goblin brutes came at Oren together. The goblin brute's blow took him, and he had nothing more to give. He had gone down to the fifth floor of the Caves.  
  was: Three goblin brutes came at Oren together. The goblin brute's blow took him, and he had nothing more to give. He had gone down to the fifth floor of the Caves.

### trailing off (44 of 200)

- Oren was barely awake. The goblin brute's blow took him, and he had nothing left. He had gone down to the fifth floor of the Caves...  
  was: Oren was barely awake. The goblin brute's blow took him, and he had nothing left. He had gone down to the fifth floor of the Caves.
- It was the fifth floor of the Caves. Oren had carried the last fight into this one; he had nothing left. The last of it was the goblin brute's blow...  
  was: It was the fifth floor of the Caves. Oren had carried the last fight into this one; he had nothing left. The last of it was the goblin brute's blow.
- One more blow would have done it; Oren's blows kept going wide. Nobody before him had gone further into the Caves. The last of it was the goblin brute's blow...  
  was: One more blow would have done it; Oren's blows kept going wide. Nobody before him had gone further into the Caves. The last of it was the goblin brute's blow.
- Oren had been tired since well before the fifth floor of the Caves. He had been worn down for a long time. The goblin brute's blow finished it...  
  was: Oren had been tired since well before the fifth floor of the Caves. He had been worn down for a long time. The goblin brute's blow finished it.
- Oren had nothing left by then, and nobody before him had gone so deep. He had been wearing out long before this fight. The last of it was the goblin brute's blow...  
  was: Oren had nothing left by then, and nobody before him had gone so deep. He had been wearing out long before this fight. The last of it was the goblin brute's blow.
- Oren was barely awake. The goblin brute's blow was the death of him, and he had nothing left. It was the fifth floor of the Caves...  
  was: Oren was barely awake. The goblin brute's blow was the death of him, and he had nothing left. It was the fifth floor of the Caves.

## a grieving speaker

Stumbled: 65 of 200 tellings.

### a word repeated (15 of 200)

- Oren could have left, and did not; he was already hurt, hurt. He got as far as the fifth floor of the Caves. The goblin brute's blow finished it.  
  was: Oren could have left, and did not; he was already hurt. He got as far as the fifth floor of the Caves. The goblin brute's blow finished it.
- Oren could have left, and did not; he was already hurt, hurt. Nobody before him had gone further into the Caves. Then the goblin brute's blow, and that was all.  
  was: Oren could have left, and did not; he was already hurt. Nobody before him had gone further into the Caves. Then the goblin brute's blow, and that was all.
- It came as Oren woke. He died to the goblin brute's blow; he had been tired, tired a while. He had gone down to the fifth floor of the Caves.  
  was: It came as Oren woke. He died to the goblin brute's blow; he had been tired a while. He had gone down to the fifth floor of the Caves.
- Oren stayed when he could have gone; he was already hurt, hurt. Nobody before him had gone further into the Caves. The last of it was the goblin brute's blow.  
  was: Oren stayed when he could have gone; he was already hurt. Nobody before him had gone further into the Caves. The last of it was the goblin brute's blow.
- Oren stayed when he could have gone, and he was already hurt, hurt. It was the fifth floor of the Caves. The goblin brute's blow was the end of it.  
  was: Oren stayed when he could have gone, and he was already hurt. It was the fifth floor of the Caves. The goblin brute's blow was the end of it.
- Oren had gone down to the fifth floor of the Caves. He was already hurt, hurt when it began, and he had nothing left. The goblin brute landed the blow.  
  was: Oren had gone down to the fifth floor of the Caves. He was already hurt when it began, and he had nothing left. The goblin brute landed the blow.

### self-correction (6 of 200)

- It was four, no, three goblin brutes against one. The goblin brute's blow took Oren, and he had nothing more to give. Nobody before him had gone further into the Caves.  
  was: It was three goblin brutes against one. The goblin brute's blow took Oren, and he had nothing more to give. Nobody before him had gone further into the Caves.
- Four, no, three goblin brutes came at Oren together. He died to the goblin brute's blow; he had nothing more to give. He got as far as the fifth floor of the Caves.  
  was: Three goblin brutes came at Oren together. He died to the goblin brute's blow; he had nothing more to give. He got as far as the fifth floor of the Caves.
- Two, no, three goblin brutes came at Oren together. The goblin brute's blow was the death of him; he had nothing left. He had gone down to the fifth floor of the Caves.  
  was: Three goblin brutes came at Oren together. The goblin brute's blow was the death of him; he had nothing left. He had gone down to the fifth floor of the Caves.
- It was two, no, three goblin brutes against one. Oren died to the goblin brute's blow; he had nothing left. It was the fifth floor of the Caves.  
  was: It was three goblin brutes against one. Oren died to the goblin brute's blow; he had nothing left. It was the fifth floor of the Caves.
- Four, no, three goblin brutes came at Oren together. The goblin brute's blow was the death of him; he had nothing left. He got as far as the fifth floor of the Caves.  
  was: Three goblin brutes came at Oren together. The goblin brute's blow was the death of him; he had nothing left. He got as far as the fifth floor of the Caves.
- Four, no, three goblin brutes came at Oren together. The goblin brute's blow took him, and he had nothing more to give. He had gone down to the fifth floor of the Caves.  
  was: Three goblin brutes came at Oren together. The goblin brute's blow took him, and he had nothing more to give. He had gone down to the fifth floor of the Caves.

### trailing off (44 of 200)

- Oren was barely awake. The goblin brute's blow took him, and he had nothing left. He had gone down to the fifth floor of the Caves...  
  was: Oren was barely awake. The goblin brute's blow took him, and he had nothing left. He had gone down to the fifth floor of the Caves.
- It was the fifth floor of the Caves. Oren had carried the last fight into this one; he had nothing left. The last of it was the goblin brute's blow...  
  was: It was the fifth floor of the Caves. Oren had carried the last fight into this one; he had nothing left. The last of it was the goblin brute's blow.
- One more blow would have done it; Oren's blows kept going wide. Nobody before him had gone further into the Caves. The last of it was the goblin brute's blow...  
  was: One more blow would have done it; Oren's blows kept going wide. Nobody before him had gone further into the Caves. The last of it was the goblin brute's blow.
- Oren had been tired since well before the fifth floor of the Caves. He had been worn down for a long time. The goblin brute's blow finished it...  
  was: Oren had been tired since well before the fifth floor of the Caves. He had been worn down for a long time. The goblin brute's blow finished it.
- Oren had nothing left by then, and nobody before him had gone so deep. He had been wearing out long before this fight. The last of it was the goblin brute's blow...  
  was: Oren had nothing left by then, and nobody before him had gone so deep. He had been wearing out long before this fight. The last of it was the goblin brute's blow.
- Oren was barely awake. The goblin brute's blow was the death of him, and he had nothing left. It was the fifth floor of the Caves...  
  was: Oren was barely awake. The goblin brute's blow was the death of him, and he had nothing left. It was the fifth floor of the Caves.

## a failing speaker

Stumbled: 65 of 200 tellings.

### a word repeated (15 of 200)

- Oren could have left, and did not; he was already hurt, hurt. He got as far as the fifth floor of the Caves. The goblin brute's blow finished it.  
  was: Oren could have left, and did not; he was already hurt. He got as far as the fifth floor of the Caves. The goblin brute's blow finished it.
- Oren could have left, and did not; he was already hurt, hurt. Nobody before him had gone further into the Caves. Then the goblin brute's blow, and that was all.  
  was: Oren could have left, and did not; he was already hurt. Nobody before him had gone further into the Caves. Then the goblin brute's blow, and that was all.
- It came as Oren woke. He died to the goblin brute's blow; he had been tired, tired a while. He had gone down to the fifth floor of the Caves.  
  was: It came as Oren woke. He died to the goblin brute's blow; he had been tired a while. He had gone down to the fifth floor of the Caves.
- Oren stayed when he could have gone; he was already hurt, hurt. Nobody before him had gone further into the Caves. The last of it was the goblin brute's blow.  
  was: Oren stayed when he could have gone; he was already hurt. Nobody before him had gone further into the Caves. The last of it was the goblin brute's blow.
- Oren stayed when he could have gone, and he was already hurt, hurt. It was the fifth floor of the Caves. The goblin brute's blow was the end of it.  
  was: Oren stayed when he could have gone, and he was already hurt. It was the fifth floor of the Caves. The goblin brute's blow was the end of it.
- Oren had gone down to the fifth floor of the Caves. He was already hurt, hurt when it began, and he had nothing left. The goblin brute landed the blow.  
  was: Oren had gone down to the fifth floor of the Caves. He was already hurt when it began, and he had nothing left. The goblin brute landed the blow.

### self-correction (6 of 200)

- It was four, no, three goblin brutes against one. The goblin brute's blow took Oren, and he had nothing more to give. Nobody before him had gone further into the Caves.  
  was: It was three goblin brutes against one. The goblin brute's blow took Oren, and he had nothing more to give. Nobody before him had gone further into the Caves.
- Four, no, three goblin brutes came at Oren together. He died to the goblin brute's blow; he had nothing more to give. He got as far as the fifth floor of the Caves.  
  was: Three goblin brutes came at Oren together. He died to the goblin brute's blow; he had nothing more to give. He got as far as the fifth floor of the Caves.
- Two, no, three goblin brutes came at Oren together. The goblin brute's blow was the death of him; he had nothing left. He had gone down to the fifth floor of the Caves.  
  was: Three goblin brutes came at Oren together. The goblin brute's blow was the death of him; he had nothing left. He had gone down to the fifth floor of the Caves.
- It was two, no, three goblin brutes against one. Oren died to the goblin brute's blow; he had nothing left. It was the fifth floor of the Caves.  
  was: It was three goblin brutes against one. Oren died to the goblin brute's blow; he had nothing left. It was the fifth floor of the Caves.
- Four, no, three goblin brutes came at Oren together. The goblin brute's blow was the death of him; he had nothing left. He got as far as the fifth floor of the Caves.  
  was: Three goblin brutes came at Oren together. The goblin brute's blow was the death of him; he had nothing left. He got as far as the fifth floor of the Caves.
- Four, no, three goblin brutes came at Oren together. The goblin brute's blow took him, and he had nothing more to give. He had gone down to the fifth floor of the Caves.  
  was: Three goblin brutes came at Oren together. The goblin brute's blow took him, and he had nothing more to give. He had gone down to the fifth floor of the Caves.

### trailing off (44 of 200)

- Oren was barely awake. The goblin brute's blow took him, and he had nothing left. He had gone down to the fifth floor of the Caves...  
  was: Oren was barely awake. The goblin brute's blow took him, and he had nothing left. He had gone down to the fifth floor of the Caves.
- It was the fifth floor of the Caves. Oren had carried the last fight into this one; he had nothing left. The last of it was the goblin brute's blow...  
  was: It was the fifth floor of the Caves. Oren had carried the last fight into this one; he had nothing left. The last of it was the goblin brute's blow.
- One more blow would have done it; Oren's blows kept going wide. Nobody before him had gone further into the Caves. The last of it was the goblin brute's blow...  
  was: One more blow would have done it; Oren's blows kept going wide. Nobody before him had gone further into the Caves. The last of it was the goblin brute's blow.
- Oren had been tired since well before the fifth floor of the Caves. He had been worn down for a long time. The goblin brute's blow finished it...  
  was: Oren had been tired since well before the fifth floor of the Caves. He had been worn down for a long time. The goblin brute's blow finished it.
- Oren had nothing left by then, and nobody before him had gone so deep. He had been wearing out long before this fight. The last of it was the goblin brute's blow...  
  was: Oren had nothing left by then, and nobody before him had gone so deep. He had been wearing out long before this fight. The last of it was the goblin brute's blow.
- Oren was barely awake. The goblin brute's blow was the death of him, and he had nothing left. It was the fifth floor of the Caves...  
  was: Oren was barely awake. The goblin brute's blow was the death of him, and he had nothing left. It was the fifth floor of the Caves.

The narrator, through `say`: 0 of 200 stumbled.

# Arrivals

What the visitor notices on reaching a floor, told from its families' traces (`data/telling/traces/`; a family without a file is worded by `_.ron`, which names nothing). In play this follows the place's own words.

## a scout awake

Facts: Dwellers { family: "Goblin", band: Several } 62, Roaming { family: "Goblin", band: Few } 56, Sleeping { family: "Goblin", band: Several } 65, Dwellers { family: "Rat", band: Several } 37, Sleeping { family: "Rat", band: Several } 58, Ground { what: "water", band: Several } 55, Ground { what: "grass", band: Many } 45.

Angles that fit: abroad 56, plain 40.

### abroad (117 of 200)

- Bare feet slap on stone, near and then far. A thin squeak from a crack in the stone, then quiet.  
  `gob-ro-bare · rat-sl-squeak`
- Bare feet slap on stone, near and then far. The heaps of scraps shift, all along the wall.  
  `gob-ro-bare · rat-sl-nests`
- Bare feet slap on stone, near and then far. Something rustles in a heap of scraps, and settles.  
  `gob-ro-bare · rat-sl-rustle`
- The ash of the fire is still warm. A thin squeak from a crack in the stone, then quiet.  
  `gob-ro-fire · rat-sl-squeak`
- A harsh voice, somewhere ahead, then another. The heaps of scraps shift, all along the wall.  
  `gob-ro-voices · rat-sl-nests`
- A harsh voice, somewhere ahead, then another. Something rustles in a heap of scraps, and settles.  
  `gob-ro-voices · rat-sl-rustle`

### plain (83 of 200)

- Scraps of rag are tied to the stones, a knot to each.  
  `gob-dw-rags`
- Ash from a small fire, and gnawed bones around it.  
  `gob-dw-fire`
- Beds of torn cloth lie in a row along the wall.  
  `gob-dw-beds`
- Goblins have been here: the marks on the wall are theirs.  
  `gob-dw-marks`

## the warren

Facts: Dwellers { family: "Goblin", band: Many } 85, Roaming { family: "Goblin", band: Few } 64, Sleeping { family: "Goblin", band: Several } 68, Dwellers { family: "GoblinBrute", band: Few } 14, Sleeping { family: "GoblinBrute", band: Few } 47, New { family: "GoblinBrute" } 80, Ground { what: "barricade", band: Several } 70, Ground { what: "fire", band: Few } 65, Ground { what: "tunnel", band: Few } 50.

Angles that fit: crowded 70, abroad 64, newcomer 80, plain 40.

### abroad (50 of 200)

- Bare feet slap on stone, near and then far. Slow breath, deep and loud, from somewhere in the dark.  
  `gob-ro-bare · bru-sl-breath`
- Bare feet slap on stone, near and then far. Something big heaves and settles, off in the dark.  
  `gob-ro-bare · bru-sl-heave`
- The ash of the fire is still warm. Slow breath, deep and loud, from somewhere in the dark.  
  `gob-ro-fire · bru-sl-breath`
- The ash of the fire is still warm. Something big heaves and settles, off in the dark.  
  `gob-ro-fire · bru-sl-heave`
- A harsh voice, somewhere ahead, then another. Slow breath, deep and loud, from somewhere in the dark.  
  `gob-ro-voices · bru-sl-breath`
- A harsh voice, somewhere ahead, then another. Something big heaves and settles, off in the dark.  
  `gob-ro-voices · bru-sl-heave`

### crowded (53 of 200)

- Beds of torn cloth lie in a row along the wall. Bones lie split open by the wall.  
  `gob-dw-beds · bru-dw-a-split`
- Goblins have been here: the marks on the wall are theirs. Bones lie split open by the wall.  
  `gob-dw-marks · bru-dw-a-split`
- Scraps of rag are tied to the stones, a knot to each. Bones lie split open by the wall.  
  `gob-dw-rags · bru-dw-a-split`
- Ash from a small fire, and gnawed bones around it. Bones lie split open by the wall.  
  `gob-dw-fire · bru-dw-a-split`
- The air is thick with old smoke and wet fur. Bones lie split open by the wall.  
  `gob-dw-smoke · bru-dw-a-split`

### newcomer (69 of 200)

- Prints of a size the floors above had none of. Goblins have been here: the marks on the wall are theirs.  
  `bru-ne-prints · gob-dw-marks`
- Prints of a size the floors above had none of. Ash from a small fire, and gnawed bones around it.  
  `bru-ne-prints · gob-dw-fire`
- Split bones lie about, a kind of mess not seen above. Goblins have been here: the marks on the wall are theirs.  
  `bru-ne-split · gob-dw-marks`
- Prints of a size the floors above had none of. Beds of torn cloth lie in a row along the wall.  
  `bru-ne-prints · gob-dw-beds`
- Split bones lie about, a kind of mess not seen above. Beds of torn cloth lie in a row along the wall.  
  `bru-ne-split · gob-dw-beds`
- Split bones lie about, a kind of mess not seen above. Ash from a small fire, and gnawed bones around it.  
  `bru-ne-split · gob-dw-fire`

### plain (28 of 200)

- Ash from a small fire, and gnawed bones around it.  
  `gob-dw-fire`
- Scraps of rag are tied to the stones, a knot to each.  
  `gob-dw-rags`
- Beds of torn cloth lie in a row along the wall.  
  `gob-dw-beds`
- The air is thick with old smoke and wet fur.  
  `gob-dw-smoke`
- Goblins have been here: the marks on the wall are theirs.  
  `gob-dw-marks`

## the deep, broken

Facts: Dwellers { family: "CaveApe", band: Few } 100, Sleeping { family: "CaveApe", band: Few } 90, New { family: "CaveApe" } 80, Unknown { family: "CaveApe" } 0, Ground { what: "chasm", band: Many } 60, Ground { what: "water", band: Many } 55.

Angles that fit: asleep 90, newcomer 80, plain 40.

### asleep (82 of 200)

- Off in the dark, something turns over in its sleep. There are droppings in the corners.  
  `sl-turns · dw-droppings`
- Somewhere close, slow breathing, and scraps of hide where something ate.  
  `sl-breathing + dw-eaten`
- Snoring, off in the dark, with old marks low on the walls.  
  `sl-snoring + dw-walls`
- Snoring, off in the dark, and scraps of hide where something ate.  
  `sl-snoring + dw-eaten`
- Somewhere close, slow breathing, with old marks low on the walls.  
  `sl-breathing + dw-walls`
- Snoring, off in the dark, and there are droppings in the corners.  
  `sl-snoring + dw-droppings`

### newcomer (80 of 200)

- Prints of a new shape in the dirt. Small bones lie picked clean by the wall.  
  `ne-prints · dw-bones`
- Some of the marks here are not like the ones above. The ground is worn smooth along one wall.  
  `ne-marks · dw-worn`
- There is a smell here that was not on the floors above. Small bones lie picked clean by the wall.  
  `ne-smell · dw-bones`
- Prints of a new shape in the dirt. The ground is worn smooth along one wall.  
  `ne-prints · dw-worn`
- Some of the marks here are not like the ones above. Small bones lie picked clean by the wall.  
  `ne-marks · dw-bones`
- There is a smell here that was not on the floors above. The ground is worn smooth along one wall.  
  `ne-smell · dw-worn`

### plain (38 of 200)

- Small bones lie picked clean by the wall.  
  `dw-bones`
- The ground is worn smooth along one wall.  
  `dw-worn`
- A hollow in the dirt, the size of a body.  
  `dw-hollow`
- There is a smell here, of something living.  
  `dw-smell`

## all asleep

Facts: Dwellers { family: "Goblin", band: Several } 66, Sleeping { family: "Goblin", band: Several } 73, Dwellers { family: "Rat", band: Few } 33, Sleeping { family: "Rat", band: Few } 56.

Angles that fit: asleep 73, plain 40.

### asleep (132 of 200)

- Heaps of rags rise and fall, here and there in the dark. There are droppings at the foot of the wall.  
  `gob-sl-heaps · rat-dw-a-droppings`
- Someone mutters in their sleep, off to one side. There are droppings at the foot of the wall.  
  `gob-sl-mutter · rat-dw-a-droppings`
- A low grunt, and a dry cough, in the dark. There are droppings at the foot of the wall.  
  `gob-sl-grunt · rat-dw-a-droppings`

### plain (68 of 200)

- Scraps of rag are tied to the stones, a knot to each.  
  `gob-dw-rags`
- Ash from a small fire, and gnawed bones around it.  
  `gob-dw-fire`
- Beds of torn cloth lie in a row along the wall.  
  `gob-dw-beds`
- Goblins have been here: the marks on the wall are theirs.  
  `gob-dw-marks`

## crowded

Facts: Dwellers { family: "Goblin", band: Many } 58, Roaming { family: "Goblin", band: Few } 58, Sleeping { family: "Goblin", band: Several } 60, Dwellers { family: "Rat", band: Several } 33, Roaming { family: "Rat", band: Several } 66, Dwellers { family: "GoblinBrute", band: Few } 8, Sleeping { family: "GoblinBrute", band: Few } 44.

Angles that fit: crowded 70, abroad 66, plain 40.

### abroad (79 of 200)

- Chittering from several corners at once. Heaps of rags rise and fall, here and there in the dark.  
  `rat-ro-chittering · gob-sl-heaps`
- Claws scrabble on stone, close by, then stop. Someone mutters in their sleep, off to one side.  
  `rat-ro-scrabble · gob-sl-mutter`
- A quick pattering crosses the dark ahead. Someone mutters in their sleep, off to one side.  
  `rat-ro-pattering · gob-sl-mutter`
- Fresh crumbs and a trail of small prints across the dirt. Someone mutters in their sleep, off to one side.  
  `rat-ro-crumbs · gob-sl-mutter`
- Claws scrabble on stone, close by, then stop. A low grunt, and a dry cough, in the dark.  
  `rat-ro-scrabble · gob-sl-grunt`
- Fresh crumbs and a trail of small prints across the dirt. A low grunt, and a dry cough, in the dark.  
  `rat-ro-crumbs · gob-sl-grunt`

### crowded (77 of 200)

- Beds of torn cloth lie in a row along the wall. There are droppings at the foot of the wall, with long gouges in the wall.  
  `gob-dw-beds · rat-dw-a-droppings + bru-dw-a-gouges`
- Goblins have been here: the marks on the wall are theirs. There are droppings at the foot of the wall, with long gouges in the wall.  
  `gob-dw-marks · rat-dw-a-droppings + bru-dw-a-gouges`
- Scraps of rag are tied to the stones, a knot to each. There are droppings at the foot of the wall, with long gouges in the wall.  
  `gob-dw-rags · rat-dw-a-droppings + bru-dw-a-gouges`
- Ash from a small fire, and gnawed bones around it. There are droppings at the foot of the wall, with long gouges in the wall.  
  `gob-dw-fire · rat-dw-a-droppings + bru-dw-a-gouges`
- The air is thick with old smoke and wet fur. There are droppings at the foot of the wall, with long gouges in the wall.  
  `gob-dw-smoke · rat-dw-a-droppings + bru-dw-a-gouges`

### plain (44 of 200)

- Scraps of rag are tied to the stones, a knot to each.  
  `gob-dw-rags`
- Ash from a small fire, and gnawed bones around it.  
  `gob-dw-fire`
- Beds of torn cloth lie in a row along the wall.  
  `gob-dw-beds`
- Goblins have been here: the marks on the wall are theirs.  
  `gob-dw-marks`
- The air is thick with old smoke and wet fur.  
  `gob-dw-smoke`

## a newcomer, unseen

Facts: Dwellers { family: "Goblin", band: Many } 75, Sleeping { family: "Goblin", band: Many } 77, Dwellers { family: "GoblinShaman", band: Few } 25, Roaming { family: "GoblinShaman", band: Few } 56, Sleeping { family: "GoblinShaman", band: Few } 46, New { family: "GoblinShaman" } 80, Unknown { family: "GoblinShaman" } 0.

Angles that fit: crowded 70, abroad 56, newcomer 80, plain 40.

### abroad (41 of 200)

- The chalk is smudged and still damp. A low grunt, and a dry cough, in the dark.  
  `sha-ro-warm · gob-sl-grunt`
- The chalk is smudged and still damp. Someone mutters in their sleep, off to one side.  
  `sha-ro-warm · gob-sl-mutter`
- Bones rattle, near and then far. A low grunt, and a dry cough, in the dark.  
  `sha-ro-rattle · gob-sl-grunt`
- Bones rattle, near and then far. Someone mutters in their sleep, off to one side.  
  `sha-ro-rattle · gob-sl-mutter`
- A low chant, somewhere ahead, and a sharp smell of smoke. A low grunt, and a dry cough, in the dark.  
  `sha-ro-chant · gob-sl-grunt`
- A low chant, somewhere ahead, and a sharp smell of smoke. Someone mutters in their sleep, off to one side.  
  `sha-ro-chant · gob-sl-mutter`

### crowded (56 of 200)

- Beds of torn cloth lie in a row along the wall. Burnt herbs have left a sharp smell.  
  `gob-dw-beds · sha-dw-a-herbs`
- Goblins have been here: the marks on the wall are theirs. Burnt herbs have left a sharp smell.  
  `gob-dw-marks · sha-dw-a-herbs`
- Scraps of rag are tied to the stones, a knot to each. Burnt herbs have left a sharp smell.  
  `gob-dw-rags · sha-dw-a-herbs`
- Ash from a small fire, and gnawed bones around it, with bones on a cord.  
  `gob-dw-fire + sha-dw-a-cord`
- The air is thick with old smoke and wet fur, with bones on a cord.  
  `gob-dw-smoke + sha-dw-a-cord`

### newcomer (75 of 200)

- Chalk circles cover the stone, a thing the floors above did not have. Goblins have been here: the marks on the wall are theirs.  
  `sha-ne-chalk · gob-dw-marks`
- A sharp smell of burnt herbs, new on this floor. Ash from a small fire, and gnawed bones around it.  
  `sha-ne-smell · gob-dw-fire`
- Bones hang on cords across the passage, which was bare above. Goblins have been here: the marks on the wall are theirs.  
  `sha-ne-cord · gob-dw-marks`
- Chalk circles cover the stone, a thing the floors above did not have. Ash from a small fire, and gnawed bones around it.  
  `sha-ne-chalk · gob-dw-fire`
- A sharp smell of burnt herbs, new on this floor. Goblins have been here: the marks on the wall are theirs.  
  `sha-ne-smell · gob-dw-marks`
- Chalk circles cover the stone, a thing the floors above did not have. Beds of torn cloth lie in a row along the wall.  
  `sha-ne-chalk · gob-dw-beds`

### plain (28 of 200)

- Ash from a small fire, and gnawed bones around it.  
  `gob-dw-fire`
- Scraps of rag are tied to the stones, a knot to each.  
  `gob-dw-rags`
- Beds of torn cloth lie in a row along the wall.  
  `gob-dw-beds`
- The air is thick with old smoke and wet fur.  
  `gob-dw-smoke`
- Goblins have been here: the marks on the wall are theirs.  
  `gob-dw-marks`

## one sleeper

Facts: Dwellers { family: "Rat", band: Few } 100, Sleeping { family: "Rat", band: Few } 90.

Angles that fit: asleep 90, plain 40.

### asleep (140 of 200)

- The nest of cloth shifts a little, as if it breathes. There are droppings at the foot of the wall.  
  `rat-sl-nest · rat-dw-a-droppings`
- Something rustles in a heap of scraps, and settles. There are droppings at the foot of the wall.  
  `rat-sl-rustle · rat-dw-a-droppings`
- A thin squeak from a crack in the stone, then quiet. There are droppings at the foot of the wall.  
  `rat-sl-squeak · rat-dw-a-droppings`

### plain (60 of 200)

- Small dark droppings lie along the foot of the wall.  
  `rat-dw-droppings`
- Rats have been here, and not long ago.  
  `rat-dw-rats`
- A nest of shredded cloth sits in a gap in the stone.  
  `rat-dw-nest`
- Everything low is gnawed, the wood white at the edges.  
  `rat-dw-gnawed`

