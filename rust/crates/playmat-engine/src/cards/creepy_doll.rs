//! Creepy Doll: "Indestructible. Whenever Creepy Doll deals combat damage to a creature, flip a coin. If you win the
//! flip, destroy that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CreepyDoll.CreepyDollTriggeredAbility",
        "new DealsCombatDamageToACreatureTriggeredAbility(new CreepyDollEffect(), false, true)",
        any_batch,
    ),
    Handler::effect("CreepyDoll.CreepyDollEffect", apply),
];

fn flip_coin_winnable(game: &mut Game, d: &mut dyn Decider, controller: Seat, source: ObjId) -> Option<bool> {
    let chosen = choose_use(game, d, controller, "Heads or tails?")?;
    let mut result = game.rng.next_boolean();
    if cards::any_replacement(game, cards::EventType::FlipCoins) {
        let mut ev = cards::Event {
            amount: i32::from(result),
            combat: chosen,
            source: Some(source),
            ..cards::Event::new(cards::EventType::FlipCoins, controller)
        };
        if cards::replace_event(game, &mut ev, 0) {
            result = chosen;
        } else {
            result = ev.amount != 0;
        }
    }
    Some(result == chosen)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if flip_coin_winnable(game, d, cx.controller(), cx.source_id())? && game.obj(target).zone == Zone::Battlefield {
        destroy(game, target);
    }
    Some(())
}
