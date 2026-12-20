//! Wild Magic Surge: "Destroy target permanent an opponent controls. Its controller reveals cards from the top of
//! their library until they reveal a permanent card that shares a card type with that permanent. They put that card
//! onto the battlefield and the rest on the bottom of their library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WildMagicSurge.WildMagicSurgeEffect", apply)];

const PERMANENT_TYPES: [CardType; 6] = [
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Land,
    CardType::Planeswalker,
];

/// Destroys the targeted permanent, reveals cards from its controller's library until a permanent card sharing a
/// card type with it is found, puts that card onto the battlefield, and puts the rest on the bottom in a random
/// order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = game.obj(perm).controller;
    let perm_types: Vec<CardType> =
        PERMANENT_TYPES.into_iter().filter(|&t| game.has_type(perm, t)).collect();
    destroy(game, perm);
    let lib = game.player(controller).library.clone();
    let mut revealed = Vec::new();
    let mut found = None;
    for card in lib {
        revealed.push(card);
        let is_permanent = PERMANENT_TYPES.into_iter().any(|t| game.has_type(card, t));
        if is_permanent && perm_types.iter().any(|&t| game.has_type(card, t)) {
            found = Some(card);
            break;
        }
    }
    if !revealed.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = revealed.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards,
        });
    }
    if let Some(card) = found {
        put_onto_battlefield(game, d, card, controller);
        if d.stopped() {
            return None;
        }
    }
    let rest: Vec<ObjId> = revealed.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !put_on_library(game, d, controller, &rest, false, false) {
        return None;
    }
    Some(())
}
