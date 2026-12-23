//! Pain Distributor: "Menace. Whenever a player casts their first spell each turn, they create a Treasure token.
//! Whenever an artifact an opponent controls is put into a graveyard from the battlefield, Pain Distributor deals
//! 1 damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("PainDistributor.PainDistributorPredicate", first_spell_this_turn),
    Handler::effect("PainDistributor.PainDistributorEffect", damage_controller),
];

/// True when the spell is the first spell its controller has cast this turn.
fn first_spell_this_turn(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let caster = game.obj(id).controller;
    game.watch.spells.iter().filter(|s| s.caster == caster).count() == 1
}

/// Deals 1 damage to the player who controlled the artifact that died.
fn damage_controller(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((_, ctrl)) = cx.item.died else { return Some(()) };
    deal_damage(game, cx.source_id(), Target::Player(ctrl), 1, false);
    Some(())
}
