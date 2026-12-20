//! Will of the Jeskai: "Choose one. If you control a commander as you cast this spell, you may choose both instead.
//! * Each player may discard their hand and draw five cards.
//! * Each instant and sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal
//!   to its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WillOfTheJeskai.WillOfTheJeskaiEffect", apply)];

fn players_in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect()
}

/// Asks each player in turn order whether to discard their hand and draw five; each player who chose yes then
/// discards their hand and draws five cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut wheelers = Vec::new();
    for p in players_in_range(game, you) {
        if choose_use(game, d, p, "Discard your hand and draw five?")? {
            if log::kept(game) {
                log::inform(game, format!("{} chooses to discard their hand and draw five", log::player(p)));
            }
            wheelers.push(p);
        }
    }
    for p in wheelers {
        for c in game.player(p).hand.clone() {
            discard_card(game, p, c);
        }
        dredge_or_draw(game, d, p, 5);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
