//! Sins of the Father (Star Wars): "Exile target player's graveyard. That player loses 1 life for each instant or
//! sorcery card exiled this way."
//! Note: matches XMage Java, which only exiles instant and sorcery cards from the target player's graveyard.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SinsOfTheFatherStarWars.TheSinsOfTheFatherEffect", apply)];

/// Exiles each instant or sorcery card from the targeted player's graveyard and makes that player lose 1 life for
/// each card exiled this way (matching XMage's implementation).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let yard: Vec<ObjId> = game.player(target).graveyard.clone();
    let mut exiled = 0;
    for card in yard {
        let is_instant_or_sorcery = {
            let def = &game.obj(card).def;
            def.is(CardType::Instant) || def.is(CardType::Sorcery)
        };
        if is_instant_or_sorcery && game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Exile);
            if game.obj(card).zone == Zone::Exile {
                exiled += 1;
            }
        }
    }
    if exiled > 0 {
        lose_life_by(game, target, exiled, Some(cx.source_id()), false);
    }
    Some(())
}
