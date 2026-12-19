//! Instigator: "{1}{B}{B}, {T}, Discard a card: Creatures target player controls attack this turn if able."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("Instigator.InstigatorEffect", apply)];

/// Adds an end-of-turn `AttacksIfAbleAllEffect` scoped to creatures controlled by the target player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let filter = Filter(vec![Pred::Type { t: CardType::Creature }, Pred::Controller { who: "you".into() }]);
    let e = EffectDef::AttacksIfAbleAllEffect { filter, this_turn: true };
    game.eot_effects.push((e, target_player, cx.source_id()));
    Some(())
}
