//! Kept path: this module lives in `base` now (docs/plans/game-split.md).

pub use crate::base::hint::*;

use crate::ai;
use crate::base::fx::Fx;
use crate::base::hint::{Trigger as HintTrigger, fire_in as hint_fire_in, pending as hint_pending};
use crate::base::resolve::Resolve;
use crate::combat;
use crate::vault;

/// After the player's view is refreshed (`Command::UpdateFov`): what the first sight of a
/// hostile, a wind-up's ground or being outnumbered explains. Each check runs only while its
/// hint is unseen.
pub(crate) fn sight(r: &mut Resolve<'_>) {
    if hint_pending(r.state(), HintTrigger::HostileSeen) && !ai::intents(r.state()).is_empty() {
        hint_fire_in(r, HintTrigger::HostileSeen);
    }
    if hint_pending(r.state(), HintTrigger::Telegraph)
        && !crate::base::technique::telegraphed(r.state()).is_empty()
    {
        hint_fire_in(r, HintTrigger::Telegraph);
    }
    if hint_pending(r.state(), HintTrigger::Outnumbered)
        && combat::outnumbered(r.state(), r.state().player()) > 0
    {
        hint_fire_in(r, HintTrigger::Outnumbered);
    }
    if hint_pending(r.state(), HintTrigger::FirstSign)
        && let Some(at) = vault::sign_seen(r.state())
    {
        hint_fire_in(r, HintTrigger::FirstSign);
        r.beside().fx.push(Fx::Sign { at });
    }
}
