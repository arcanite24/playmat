//! Ill-Gotten Gains: "Exile Ill-Gotten Gains. Each player discards their hand, then returns up to three cards from
//! their graveyard to their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IllGottenGains.IllGottenGainsEffect", apply)];

/// Players still in the game, from `you` in turn order (`getPlayersInRange`).
fn in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|p| !game.player(*p).lost).collect()
}

/// Each player in turn order chooses up to three cards from their graveyard and returns them to their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let rule = item_rule(game, cx.item);
    for p in in_range(game, cx.controller()) {
        let gy = game.player(p).graveyard.clone();
        let picked = choose_cards(game, d, p, &gy, &gy, 0, 3, &rule)?;
        for c in picked {
            if game.obj(c).zone == Zone::Graveyard {
                game.move_to(c, Zone::Hand);
            }
        }
    }
    Some(())
}
