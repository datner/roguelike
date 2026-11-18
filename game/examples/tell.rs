//! Prints tellings of the named fact sets (`telling::samples`), grouped by angle, with the
//! fragment ids beside each line, as Markdown: `scripts/tell.sh` writes it to
//! `docs/telling/samples.md` for the owner to read (docs/plans/telling.md, The owner reads
//! samples). For the tired archer it also finds the seeds that give the owner's examples.
//!
//! Usage: `cargo run -q -p game --example tell [TELLINGS]` (default 200 a set).

use std::collections::BTreeMap;
use std::path::Path;

use game::telling::samples::{self, Sample};
use game::telling::{Know, Occasion, Speaker, State, Stumble, Telling, Words, say, tell, traces};

/// The owner's two examples, and the angle each is told under.
const OWNER: [(&str, &str); 2] = [
    (
        "slow-decline",
        "Ana had been tired since well before the third floor of the Caves. Tired is how two \
         goblins happen. One of them landed the blow.",
    ),
    (
        "ironic",
        "Ana could put an arrow wherever she liked. The goblin that killed her was close \
         enough to touch. There had been two of them, and she had been tired a while.",
    ),
];
/// Distinct tellings shown for each angle.
const SHOWN: usize = 6;
/// Seeds searched for an owner's example.
const SEARCH: u64 = 200_000;

fn ids(telling: &Telling) -> String {
    let ornament = telling.ornament.iter().map(|id| format!("({id})"));
    telling
        .lines
        .iter()
        .filter(|line| !line.told.is_empty())
        .map(|line| {
            line.told
                .iter()
                .map(|told| told.fragment.as_str())
                .collect::<Vec<_>>()
                .join(" + ")
        })
        .chain(ornament)
        .collect::<Vec<_>>()
        .join(" · ")
}

fn show(
    words: &Words,
    occasion: Occasion,
    sample: &Sample,
    count: u64,
    mut speaker: Speaker,
    title: &str,
) {
    println!("## {title}\n");
    let known = speaker.know.filter(&sample.facts);
    let facts: Vec<String> = known
        .0
        .iter()
        .map(|weighed| format!("{:?} {}", weighed.fact.key(), weighed.weight))
        .collect();
    println!("Facts the teller knows: {}.\n", facts.join(", "));
    let candidates: Vec<String> = game::telling::tell::candidates(words, occasion, &known)
        .iter()
        .map(|(angle, fit)| format!("{} {fit}", angle.name))
        .collect();
    println!("Angles that fit: {}.\n", candidates.join(", "));
    if !speaker.tics.is_empty() {
        println!("Tics: {}.\n", speaker.tics.join(", "));
    }

    let mut by_angle: BTreeMap<String, (u64, Vec<Telling>)> = BTreeMap::new();
    let mut ornaments = 0;
    for seed in 0..count {
        let telling = tell(
            words,
            occasion,
            &sample.about,
            &sample.facts,
            &speaker,
            seed,
        );
        ornaments += u64::from(telling.ornament.is_some());
        speaker.used(&telling);
        let entry = by_angle.entry(telling.angle.clone()).or_default();
        entry.0 += 1;
        if entry.1.len() < SHOWN && !entry.1.iter().any(|t| t.text() == telling.text()) {
            entry.1.push(telling);
        }
    }
    println!("Ornaments: {ornaments} of {count} tellings.\n");
    for (angle, (times, tellings)) in &by_angle {
        println!("### {angle} ({times} of {count})\n");
        for telling in tellings {
            println!("- {}  \n  `{}`", telling.text(), ids(telling));
        }
        println!();
    }
}

fn owner(words: &Words) {
    let sample = samples::tired_archer();
    println!("## The owner's examples\n");
    println!("The tired archer's facts, told by the narrator with no history.\n");
    for (angle, text) in OWNER {
        let found = (0..SEARCH).find_map(|seed| {
            let telling = tell(
                words,
                Occasion::Death,
                &sample.about,
                &sample.facts,
                &Speaker::narrator(),
                seed,
            );
            (telling.angle == angle && telling.text() == text).then_some((seed, telling))
        });
        match found {
            Some((seed, telling)) => {
                println!(
                    "- {angle}, seed {seed}: {}  \n  `{}`",
                    telling.text(),
                    ids(&telling)
                );
            }
            None => println!("- {angle}: NOT REACHED: {text}"),
        }
    }
    println!();
}

fn main() {
    let count = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(200);
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data");
    let words = match Words::load(&data) {
        Ok(words) => words,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    };
    println!(
        "---\ntitle: Telling samples\ntype: note\npermalink: roguelike/telling/samples\n---\n"
    );
    println!("# Telling samples\n");
    println!(
        "Written by `scripts/tell.sh`: the narrator's tellings of named deaths, {count} each, \
         grouped by angle, at most {SHOWN} distinct a angle. Beside each line, the fragment \
         ids it was built from; strike a line by its id. [Claude]: none of these words are \
         the owner's yet.\n"
    );
    owner(&words);
    for sample in samples::all() {
        show(
            &words,
            Occasion::Death,
            &sample,
            count,
            Speaker::narrator(),
            sample.name,
        );
    }
    // A ruin's epitaph, told by a person of each temper, who knows only what camp knew.
    let ruin = samples::ruin();
    println!(
        "# Epitaphs\n\nThe ruin of a life that ended below, years ago, told by someone at camp \
         of each temper, with every tic the temper has (a person has up to three).\n"
    );
    for temper in &words.tempers {
        let tics = temper.tics.iter().map(|tic| tic.id.clone()).collect();
        let know = Know::Only(game::telling::facts::CAMP_KNOWS.to_vec());
        let speaker = Speaker::person(&temper.name, know, tics);
        show(
            &words,
            Occasion::Ruin,
            &ruin,
            count,
            speaker,
            &format!("{}, {}", ruin.name, temper.name),
        );
    }
    stumbles(&words, count);
    arrivals(&words, count);
}

/// A floor's traces, as the visitor arriving notices them, from each sample floor's facts.
fn arrivals(words: &Words, count: u64) {
    println!(
        "# Arrivals\n\nWhat the visitor notices on reaching a floor, told from its families' \
         traces (`data/telling/traces/`; a family without a file is worded by `_.ron`, which \
         names nothing). In play this follows the place's own words.\n"
    );
    let speaker = Speaker::visitor();
    for sample in samples::arrivals() {
        println!("## {}\n", sample.name);
        let facts: Vec<String> = sample
            .facts
            .0
            .iter()
            .map(|weighed| format!("{:?} {}", weighed.fact, weighed.weight))
            .collect();
        println!("Facts: {}.\n", facts.join(", "));
        let candidates: Vec<String> =
            game::telling::tell::candidates(words, Occasion::Arrival, &sample.facts)
                .iter()
                .map(|(angle, fit)| format!("{} {fit}", angle.name))
                .collect();
        println!("Angles that fit: {}.\n", candidates.join(", "));
        let mut by_angle: BTreeMap<String, (u64, Vec<Telling>)> = BTreeMap::new();
        for seed in 0..count {
            let telling = traces::tell(words, &sample.facts, &speaker, seed);
            let entry = by_angle.entry(telling.angle.clone()).or_default();
            entry.0 += 1;
            if entry.1.len() < SHOWN && !entry.1.iter().any(|t| t.text() == telling.text()) {
                entry.1.push(telling);
            }
        }
        for (angle, (times, tellings)) in &by_angle {
            println!("### {angle} ({times} of {count})\n");
            for telling in tellings {
                println!("- {}  \n  `{}`", telling.text(), ids(telling));
            }
            println!();
        }
    }
}

/// A kind of stumble: how often, and some tellings with the plain one beside each.
type Shown = (u64, Vec<(Telling, Telling)>);

/// Spoken tellings of a shaken, a grieving and a failing speaker: one in three stumbles, once
/// at most, in one of three ways; the narrator, told by `tell`, never does.
fn stumbles(words: &Words, count: u64) {
    println!(
        "# Disfluency\n\nSpoken by a person who was there (`say`), with their state set; a \
         speaker who is not steady stumbles in about one telling in three, once at most: a \
         number said wrong and put right, a telling that trails off, a word said twice. The \
         narrator and written text never do. {SHOWN} of each kind shown, with the plain \
         telling beneath for comparison.\n"
    );
    let sample = samples::rich();
    let Some(temper) = words.tempers.first() else {
        return;
    };
    for (state, title) in [
        (State::Shaken, "a shaken speaker"),
        (State::Grieving, "a grieving speaker"),
        (State::Failing, "a failing speaker"),
    ] {
        let mut speaker = Speaker::person(&temper.name, Know::All, Vec::new());
        speaker.state = state;
        let mut kinds: BTreeMap<&str, Shown> = BTreeMap::new();
        let mut stumbled = 0;
        for seed in 0..count {
            let args = (&sample.about, &sample.facts, &speaker, seed);
            let said = say(words, Occasion::Death, args.0, args.1, args.2, args.3);
            let plain = tell(words, Occasion::Death, args.0, args.1, args.2, args.3);
            let kind = match said.stumble {
                None => continue,
                Some(Stumble::Corrected(_)) => "self-correction",
                Some(Stumble::Trailed) => "trailing off",
                Some(Stumble::Repeated) => "a word repeated",
            };
            stumbled += 1;
            let entry = kinds.entry(kind).or_default();
            entry.0 += 1;
            if entry.1.len() < SHOWN && !entry.1.iter().any(|(t, _)| t.text() == said.text()) {
                entry.1.push((said, plain));
            }
        }
        println!("## {title}\n\nStumbled: {stumbled} of {count} tellings.\n");
        for (kind, (times, tellings)) in &kinds {
            println!("### {kind} ({times} of {count})\n");
            for (said, plain) in tellings {
                println!("- {}  \n  was: {}", said.text(), plain.text());
            }
            println!();
        }
    }
    let narrator = Speaker::narrator();
    let stumbles = (0..count)
        .filter(|&seed| {
            say(
                words,
                Occasion::Death,
                &sample.about,
                &sample.facts,
                &narrator,
                seed,
            )
            .stumble
            .is_some()
        })
        .count();
    println!("The narrator, through `say`: {stumbles} of {count} stumbled.\n");
}
