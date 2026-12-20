//! Edgar, King of Figaro: "When Edgar enters, draw a card for each artifact you control.
//! Two-Headed Coin: The first time you flip one or more coins each turn, those coins come up heads and you win those
//! flips."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "EdgarKingOfFigaro.EdgarKingOfFigaroEffect",
    &[EventType::FlipCoins],
    applies,
    replace,
)];

/// Tracks per-turn usage in `game.static_amounts` keyed by `(cx.source, cx.timestamp)`; cleanup clears permanent
/// static entries at end of turn. Note: without a `COIN_FLIPPED` watcher in `TurnWatch`, coins flipped before Edgar
/// entered this turn are not recorded.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && cx.left(game, 0) == 0
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.set_left(game, 1);
    let others: Vec<(ObjId, u64)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == cx.controller && o.name() == "Edgar, King of Figaro"
        })
        .map(|id| (id, game.static_at(id)))
        .collect();
    for key in others {
        match game.static_amounts.iter_mut().find(|(o, t, _)| (*o, *t) == key) {
            Some(entry) => entry.2 = 1,
            None => game.static_amounts.push((key.0, key.1, 1)),
        }
    }
    // `ev.amount = 1` sets the face to heads; `ev.combat` is the player's call (true = heads, false = tails).
    // When the player called heads, returning `false` leaves `ev.amount = 1` (heads and won). When the player called
    // tails, returning `true` forces a win in `rules.rs`.
    ev.amount = 1;
    !ev.combat
}
