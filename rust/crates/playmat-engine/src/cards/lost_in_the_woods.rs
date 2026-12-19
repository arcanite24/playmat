//! Lost in the Woods: "Whenever a creature attacks you or a planeswalker you control, reveal the top card of your
//! library. If it's a Forest card, remove that creature from combat. Then put the revealed card on the bottom of your
//! library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LostInTheWoods.LostInTheWoodsEffect", apply)];

/// Reveals the top card of the controller's library; if it is a Forest, removes the attacking creature from combat;
/// then puts the revealed card on the bottom of the library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    if log::kept(game) {
        log::inform(
            game,
            format!(
                "{} reveals {} from {}",
                log::player(you),
                log::object(game, card),
                log::object(game, cx.source_id())
            ),
        );
    }
    if game.has_subtype(card, "Forest") {
        if let Some(attacker) = cx.obj(0) {
            if game.obj(attacker).zone == Zone::Battlefield {
                remove_from_combat(game, attacker);
            }
        }
    }
    to_library(game, card, false);
    Some(())
}
