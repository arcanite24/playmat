//! Myojin of Night's Reach: "Remove a divinity counter from Myojin of Night's Reach: Each opponent discards their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MyojinOfNightsReach.MyojinOfNightsReachEffect", apply)];

/// Each opponent, in turn order from the controller, discards their entire hand in one batch per player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for i in 1..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        for c in game.player(p).hand.clone() {
            discard_card(game, p, c);
        }
        game.discarded_cards();
    }
    Some(())
}
