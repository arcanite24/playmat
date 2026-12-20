//! The Nipton Lottery: "Choose a creature at random. You gain control of that creature until end of turn. Untap it.
//! It gains haste until end of turn. Then destroy all other creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheNiptonLottery.TheNiptonLotteryEffect", apply)];

/// Picks a creature at random, gives you control of it until end of turn, untaps it, grants it haste until end of
/// turn, then destroys all other creatures.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.has_type(id, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let idx = if creatures.len() > 1 { game.rng.next_int_bound(creatures.len() as i32) as usize } else { 0 };
    let chosen = creatures[idx];
    let before = game.obj(chosen).controller;
    let zcc = game.obj(chosen).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: chosen,
        zcc,
        to: you,
        before,
        until: crate::state::ControlUntil::EndOfTurn,
    });
    if before != you {
        set_controller(game, chosen, you);
    }
    untap_permanent(game, chosen);
    grant(game, chosen, &AbilityDef::HasteAbility);
    for id in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if id != chosen && game.has_type(id, CardType::Creature) {
            destroy(game, id);
        }
    }
    Some(())
}
