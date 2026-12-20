//! Incite War: "Choose one - Creatures target player controls attack this turn if able; or creatures you control gain
//! first strike until end of turn. Entwine {2}"

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("InciteWar.InciteWarMustAttackEffect", apply)];

/// Forces creatures the target player controls to attack this turn if able.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let filter = Filter(vec![
        Pred::Type { t: CardType::Creature },
        Pred::Controller { who: "you".into() },
    ]);
    game.eot_effects.push((
        EffectDef::AttacksIfAbleAllEffect { filter, this_turn: true },
        player,
        cx.source_id(),
    ));
    Some(())
}
