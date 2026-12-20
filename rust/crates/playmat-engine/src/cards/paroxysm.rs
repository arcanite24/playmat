//! Paroxysm: "At the beginning of the upkeep of enchanted creature's controller, that player reveals the top card of
//! their library. If that card is a land card, destroy that creature. Otherwise, it gets +3/+3 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Paroxysm.ParoxysmEffect", apply)];

/// Reveals the top card of the enchanted creature's controller's library; destroys that creature if it is a land card,
/// otherwise gives it +3/+3 until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let Some((attached, att_zcc)) = game.obj(src).attached_to else { return Some(()) };
    if game.obj(attached).zone != Zone::Battlefield || game.obj(attached).zcc != att_zcc {
        return Some(());
    }
    let controller = game.obj(attached).controller;
    let Some(top) = game.player(controller).library.first().copied() else {
        return Some(());
    };
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: vec![(top, Zone::Library)],
    });
    if game.has_type(top, CardType::Land) {
        destroy_with(game, attached, false);
    } else {
        boost(game, attached, 3, 3, Duration::EndOfTurn);
    }
    Some(())
}
