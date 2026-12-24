//! Mangara's Tome: "{2}: The next time you would draw a card this turn, instead put the top card of the exiled
//! pile into its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "MangarasTome.MangarasTomeReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.left(game, 1) > 0 && ev.player == cx.controller
}

fn replace(game: &mut Game, cx: &StaticCx, _ev: &mut Event) -> bool {
    let zcc = game.obj(cx.source).zcc;
    let pile: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| game.obj(c).exiled_with == Some((cx.source, zcc)))
        .collect();
    if !pile.is_empty() {
        let idx = game.rng.next_int_bound(pile.len() as i32) as usize;
        let card = pile[idx];
        game.move_to(card, Zone::Hand);
    }
    cx.set_left(game, 0);
    true
}
