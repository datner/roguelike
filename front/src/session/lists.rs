use game::{PlayerAction, Shot, spells, take_turn, techniques, throwables};

use crate::crafting::{CraftAction, Recipes, batch_action};
use crate::input::OverlayInput;
use crate::overlay::{OverlayAction, Views};
use crate::targeting::{Aiming, ChooserAction};

use super::play::aim_or_play;
use super::{Auto, Mode, REMAINS_CHOICES, Session};

impl Session {
    pub(super) fn handle_list(&mut self, input: OverlayInput) {
        let state = &mut self.state;
        match &mut self.mode {
            Mode::Overlay(overlay) => {
                let views = Views::of(state);
                match overlay.handle(input, &views.contents()) {
                    Some(OverlayAction::Close) => self.mode = Mode::Play,
                    Some(OverlayAction::Act(action)) => take_turn(state, action),
                    None => {}
                }
            }
            Mode::Choose(chooser) => {
                let items: Vec<_> = throwables(state).iter().map(|i| i.item).collect();
                match chooser.handle(input, &items) {
                    Some(ChooserAction::Cancel) => self.mode = Mode::Play,
                    Some(ChooserAction::Pick(item)) => {
                        self.mode = aim_or_play(state, Shot::Throw(item));
                    }
                    None => {}
                }
            }
            Mode::ChooseSpell(chooser) => {
                let listed = spells(state);
                let refs: Vec<_> = listed.iter().map(|spell| spell.spell).collect();
                match chooser.handle(input, &refs) {
                    Some(ChooserAction::Cancel) => self.mode = Mode::Play,
                    Some(ChooserAction::Pick(spell)) => {
                        // A spell that can't be cast keeps the list up,
                        // with the reason in the log.
                        if let Some(aiming) = Aiming::new(state, Shot::Cast(spell)) {
                            self.mode = Mode::Aim(aiming);
                        } else if let Some(why) = listed
                            .into_iter()
                            .find(|listed| listed.spell == spell)
                            .and_then(|listed| listed.preview.blocked)
                        {
                            state.log.push(why);
                        }
                    }
                    None => {}
                }
            }
            Mode::ChooseTechnique(chooser) => {
                let listed = techniques(state);
                let refs: Vec<_> = listed.iter().map(|listed| listed.technique).collect();
                match chooser.handle(input, &refs) {
                    Some(ChooserAction::Cancel) => self.mode = Mode::Play,
                    Some(ChooserAction::Pick(technique)) => {
                        // As with spells: one that can't be performed keeps
                        // the list up, with the reason in the log.
                        if let Some(aiming) = Aiming::new(state, Shot::Technique(technique)) {
                            self.mode = Mode::Aim(aiming);
                        } else if let Some(why) = listed
                            .into_iter()
                            .find(|listed| listed.technique == technique)
                            .and_then(|listed| listed.blocked)
                        {
                            state.log.push(why);
                        }
                    }
                    None => {}
                }
            }
            Mode::ChooseStart(chooser, dungeon) => {
                let floors = game::fix::starts(state, dungeon);
                match chooser.handle(input, &floors) {
                    Some(ChooserAction::Cancel) => self.mode = Mode::Play,
                    Some(ChooserAction::Pick(floor)) => {
                        take_turn(state, PlayerAction::Start(floor));
                        self.mode = Mode::Play;
                    }
                    None => {}
                }
            }
            Mode::ChooseRemains(chooser) => {
                match chooser.handle(input, &REMAINS_CHOICES) {
                    Some(ChooserAction::Pick(Some(choice))) => {
                        take_turn(state, PlayerAction::Tend(choice));
                        self.mode = Mode::Play;
                    }
                    // Leaving them is no action: they wait for the next dive here.
                    Some(ChooserAction::Pick(None) | ChooserAction::Cancel) => {
                        self.mode = Mode::Play;
                    }
                    None => {}
                }
            }
            Mode::ChooseRecipe(list) => {
                let action = list.handle(input, state);
                self.craft(action);
            }
            Mode::Making(making) => {
                let action = making.handle(input, state);
                self.craft(action);
            }
            Mode::Help { scroll } => match input {
                OverlayInput::Up => *scroll = scroll.saturating_sub(1),
                OverlayInput::Down => *scroll = (*scroll + 1).min(self.help_extent),
                OverlayInput::Close => self.mode = Mode::Play,
                _ => {}
            },
            Mode::Play | Mode::Aim(_) | Mode::Look(_) | Mode::Scene(_) | Mode::Notice(_) => {}
        }
    }

    /// Does what the recipe list or a recipe's slots asked. A craft that
    /// can't go ahead keeps them up, the reason in the log.
    fn craft(&mut self, action: Option<CraftAction>) {
        match action {
            None => {}
            Some(CraftAction::Close) => self.mode = Mode::Play,
            Some(CraftAction::Back) => self.mode = Mode::ChooseRecipe(Recipes::default()),
            Some(CraftAction::Open(making)) => self.mode = Mode::Making(making),
            Some(CraftAction::Make(action)) => take_turn(&mut self.state, action),
            Some(CraftAction::Batch(batch)) => {
                self.batch = Some(batch);
                self.auto = Some(Auto::Craft);
                self.mode = Mode::Play;
            }
        }
    }

    /// One craft of the batch; false once it can't go on (a kept kind ran
    /// out, or the craft was refused, its reason in the log).
    pub(super) fn batch_step(&mut self) -> bool {
        let Some(batch) = &self.batch else {
            return false;
        };
        let Some(action) = batch_action(&self.state, batch) else {
            self.state.log.push("You have run out of what you picked.");
            return false;
        };
        let before = self.state.now;
        take_turn(&mut self.state, action);
        self.state.now != before
    }
}
