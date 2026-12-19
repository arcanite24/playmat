//! Reweave: "Target permanent's controller sacrifices it. If they do, that player reveals cards from the top of their
//! library until they reveal a permanent card that shares a card type with the sacrificed permanent, puts that card
//! onto the battlefield, then shuffles their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Reweave.ReweaveEffect", apply)];

/// Sacrifices the targeted permanent; if sacrificed, its controller reveals their library and puts the matching
/// permanent card onto the battlefield, then shuffles.
///
/// Matches XMage's `Reweave.java` lines 80-90 where the `break` only exits the inner card-type loop, so the entire
/// library is revealed and the last matching permanent card is chosen.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield || game.obj(perm).phased_out {
        return Some(());
    }
    let perm_zcc = game.obj(perm).zcc;
    let p_ctrl = game.obj(perm).controller;
    let all_types = [
        CardType::Artifact,
        CardType::Battle,
        CardType::Creature,
        CardType::Enchantment,
        CardType::Instant,
        CardType::Kindred,
        CardType::Land,
        CardType::Planeswalker,
        CardType::Sorcery,
    ];
    let p_types: Vec<CardType> = all_types.into_iter().filter(|t| game.has_type(perm, *t)).collect();
    sacrifice(game, perm);
    if game.obj(perm).zone == Zone::Battlefield && game.obj(perm).zcc == perm_zcc {
        return Some(());
    }
    let library: Vec<ObjId> = game.player(p_ctrl).library.clone();
    if library.is_empty() {
        return Some(());
    }
    let mut revealed: Vec<(ObjId, Zone)> = Vec::with_capacity(library.len());
    let mut found: Option<ObjId> = None;
    for card in library {
        revealed.push((card, Zone::Library));
        if game.obj(card).def.is_permanent_card() {
            for t in &p_types {
                if game.has_type(card, *t) {
                    found = Some(card);
                    break;
                }
            }
        }
    }
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: revealed,
    });
    if let Some(card) = found {
        put_onto_battlefield(game, d, card, p_ctrl);
        if d.stopped() {
            return None;
        }
    }
    let mut lib = std::mem::take(&mut game.player_mut(p_ctrl).library);
    game.rng.shuffle(&mut lib);
    game.player_mut(p_ctrl).library = lib;
    Some(())
}
