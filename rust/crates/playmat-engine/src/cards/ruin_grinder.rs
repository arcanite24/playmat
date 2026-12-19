//! Ruin Grinder: "Menace. When Ruin Grinder dies, each player may discard their hand and draw seven cards.
//! Mountaincycling {2}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RuinGrinder.RuinGrinderEffect", apply)];

/// Asks each player in turn order starting with the controller whether to discard their hand and draw seven, then
/// each player who chose yes discards their hand and draws seven cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut wheelers = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        if choose_use(game, d, p, "Discard your hand and draw seven?")? {
            if log::kept(game) {
                log::inform(game, format!("{} chooses to discard their hand and draw seven", log::player(p)));
            }
            wheelers.push(p);
        }
    }
    for p in wheelers {
        let hand = game.player(p).hand.clone();
        for c in hand {
            discard_card(game, p, c);
        }
        game.discarded_cards();
        draw(game, p, 7);
    }
    Some(())
}
