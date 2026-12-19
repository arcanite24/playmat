//! Mistmoon Griffin: "When Mistmoon Griffin dies, exile Mistmoon Griffin, then return the top creature card of your
//! graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MistmoonGriffin.MistmoonGriffinEffect", apply)];

/// Returns the top (last) creature card of the controller's graveyard to the battlefield under their control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .rfind(|&c| game.has_type(c, CardType::Creature));
    if let Some(card) = top {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
