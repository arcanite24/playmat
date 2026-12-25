//! Azula, Ruthless Firebender: "Firebending 1. Whenever Azula attacks, you may discard a card. Then you get an
//! experience counter for each player who discarded a card this turn. {2}{B}: Until end of turn, Azula gets +1/+1 for
//! each experience counter you have and gains menace."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AzulaRuthlessFirebender.OptionalOneShotEffect", optional_discard).args(&["effect"]),
    Handler::value("AzulaRuthlessFirebender.AzulaRuthlessFirebenderValue", players_who_discarded),
];

fn optional_discard(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if choose_use(game, d, cx.controller(), "Discard a card?")? {
        cx.run(game, d, cx.effects);
    }
    Some(())
}

fn players_who_discarded(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    (0..game.seats()).filter(|p| game.watch.discarded.contains(p)).count() as i32
}
