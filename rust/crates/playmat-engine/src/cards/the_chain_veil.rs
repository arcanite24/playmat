//! The Chain Veil: "At the beginning of your end step, if you didn't activate a loyalty ability of a planeswalker
//! this turn, you lose 2 life. {4}, {T}: For each planeswalker you control, you may activate one of its loyalty
//! abilities once this turn as though none of its loyalty abilities had been activated this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("TheChainVeil.TheChainVeilCondition", no_loyalty_activated),
    Handler::effect("TheChainVeil.TheChainVeilIncreaseLoyaltyUseEffect", allow_extra_loyalty),
];

fn no_loyalty_activated(game: &Game, you: Seat, _source: ObjId) -> bool {
    !game.watch.loyalty_activated.contains(&you)
}

fn allow_extra_loyalty(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let turn = game.turn;
    game.player_mut(cx.controller()).loyalty_twice_turn = Some(turn);
    Some(())
}
