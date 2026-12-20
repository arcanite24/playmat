//! Knollspine Dragon: "When Knollspine Dragon enters, you may discard your hand and draw cards equal to the damage
//! dealt to target opponent this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KnollspineDragon.KnollspineDragonEffect", apply)];

/// Discards the controller's hand, then draws cards equal to the damage dealt to the targeted opponent this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for c in game.player(you).hand.clone() {
        discard_card(game, you, c);
    }
    if let Some(opponent) = cx.player(0) {
        let amount: i32 = game
            .watch
            .damage
            .iter()
            .filter(|s| s.to == Target::Player(opponent))
            .map(|s| s.amount)
            .sum();
        if amount > 0 {
            draw(game, you, amount as usize);
        }
        return Some(());
    }
    if log::kept(game) {
        log::inform(game, format!("{} drew no cards", log::player(you)));
    }
    Some(())
}
