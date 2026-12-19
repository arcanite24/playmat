//! Droning Bureaucrats: "{X}, {T}: Each creature with mana value X can't attack or block this turn."

use super::*;
use crate::card::{Cmp, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("DroningBureaucrats.DroningBureaucratsEffect", apply)];

/// Prevents each creature with mana value X from attacking or blocking this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    let filter = Filter(vec![Pred::Type { t: CardType::Creature }, Pred::Mv { cmp: Cmp::EqualTo, n: x }]);
    let e = EffectDef::CantAttackBlockAllEffect { filter, duration: Duration::EndOfTurn };
    game.eot_effects.push((e, cx.controller(), cx.source_id()));
    Some(())
}
