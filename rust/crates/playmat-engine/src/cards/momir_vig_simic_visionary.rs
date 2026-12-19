//! Momir Vig, Simic Visionary: "Whenever you cast a blue creature spell, reveal the top card of your library. If it's
//! a creature card, put that card into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MomirVigSimicVisionary.MomirVigSimicVisionaryEffect", apply)];

/// Reveals the top card of your library and puts it into your hand if it is a creature card.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(top) = game.player(you).library.first().copied() else {
        return Some(());
    };
    if log::kept(game) {
        let src_name = log::object(game, cx.source_id());
        log::inform(
            game,
            format!("{} reveals {} from top of library ({src_name})", log::player(you), log::object(game, top)),
        );
    }
    if game.has_type(top, CardType::Creature) {
        game.move_to(top, Zone::Hand);
    }
    Some(())
}
