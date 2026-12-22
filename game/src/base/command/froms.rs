//! Each verb payload's one conversion into `Command`. They live beside
//! `Command` (the orphan rule keeps them in the crate that owns it) and are
//! one-line constructors: a verb pushed bare has no cause yet.

use crate::base::attack::Attack;
use crate::base::cache::Forfeit;
use crate::base::climb::ClimbDown;
use crate::base::command::Command;
use crate::base::damage::Damage;
use crate::base::movement::{Move, Wait};
use crate::base::opportunity::FreeBlow;
use crate::base::ranged::{Fire, Land, Throw};
use crate::base::spell::{Cast, Pay};
use crate::base::strike::Strike;

#[cfg(test)]
impl From<crate::base::testkit_verbs::Eat> for Command {
    fn from(verb: crate::base::testkit_verbs::Eat) -> Self {
        Command::Eat(verb, None)
    }
}

#[cfg(test)]
impl From<crate::base::testkit_verbs::Resist> for Command {
    fn from(verb: crate::base::testkit_verbs::Resist) -> Self {
        Command::Resist(verb, None)
    }
}

impl From<Attack> for Command {
    fn from(verb: Attack) -> Self {
        Command::Attack(verb, None)
    }
}

impl From<Forfeit> for Command {
    fn from(verb: Forfeit) -> Self {
        Command::Forfeit(verb, None)
    }
}

impl From<ClimbDown> for Command {
    fn from(verb: ClimbDown) -> Self {
        Command::ClimbDown(verb, None)
    }
}

impl From<Damage> for Command {
    fn from(verb: Damage) -> Self {
        Command::Damage(verb, None)
    }
}

impl From<Move> for Command {
    fn from(verb: Move) -> Self {
        Command::Move(verb, None)
    }
}

impl From<Wait> for Command {
    fn from(verb: Wait) -> Self {
        Command::Wait(verb, None)
    }
}

impl From<FreeBlow> for Command {
    fn from(verb: FreeBlow) -> Self {
        Command::FreeBlow(verb, None)
    }
}

impl From<Fire> for Command {
    fn from(verb: Fire) -> Self {
        Command::Fire(verb, None)
    }
}

impl From<Land> for Command {
    fn from(verb: Land) -> Self {
        Command::Land(verb, None)
    }
}

impl From<Throw> for Command {
    fn from(verb: Throw) -> Self {
        Command::Throw(verb, None)
    }
}

impl From<Cast> for Command {
    fn from(verb: Cast) -> Self {
        Command::Cast(verb, None)
    }
}

impl From<Pay> for Command {
    fn from(verb: Pay) -> Self {
        Command::Pay(verb, None)
    }
}

impl From<Strike> for Command {
    fn from(verb: Strike) -> Self {
        Command::Strike(verb, None)
    }
}
