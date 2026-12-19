//! Scarlet Witch, Chaotic Avenger: "Whenever Scarlet Witch deals combat damage to a player, look
//! at the top two cards of your library, then exile them face down. Then you may cast a Hero or
//! noncreature spell from among cards exiled with Scarlet Witch without paying its mana cost."

use super::*;
use crate::state::LookedAt;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScarletWitchChaoticAvenger.ScarletWitchChaoticAvengerEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let top: Vec<ObjId> = game.player(you).library.iter().take(2).copied().collect();
    if !top.is_empty() {
        game.looked_at.push(LookedAt { viewer: you, source: src, zcc, bare: false, cards: top.clone() });
        for c in top {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile {
                game.exiled_for_source.push((src, zcc, c));
                game.obj_mut(c).exiled_face_down = true;
            }
        }
    }
    let matching: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter(|(s, z, c)| {
            *s == src
                && *z == zcc
                && game.obj(*c).zone == Zone::Exile
                && (!game.has_type(*c, CardType::Creature) || game.has_subtype(*c, "Hero"))
        })
        .map(|(_, _, c)| *c)
        .collect();
    let card = match matching.len() {
        0 => None,
        1 => Some(matching[0]),
        _ => {
            let rule = item_rule(game, cx.item);
            choose_cards(game, d, you, &matching, &matching, 0, 1, &rule)?.first().copied()
        }
    };
    if let Some(card) = card {
        let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
        if choose_use(game, d, you, &message)? {
            cast_free(game, d, you, card);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
