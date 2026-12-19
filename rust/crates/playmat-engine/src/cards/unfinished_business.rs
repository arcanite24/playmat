//! Unfinished Business: "Return target creature card from your graveyard to the battlefield, then return up to two
//! target Aura and/or Equipment cards from your graveyard to the battlefield attached to that creature."

use super::*;
use crate::card::{PutCards, TargetDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("UnfinishedBusiness.UnfinishedBusinessEffect", apply)];

/// Returns the targeted creature card from your graveyard to the battlefield, then returns the targeted Aura and/or
/// Equipment cards (leaving Auras in the graveyard if they can't enchant that creature) attached to it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let target_creature = cx.obj(0).filter(|&c| game.obj(c).zone == Zone::Graveyard);
    let creature_perm = if let Some(c) = target_creature {
        if !put_cards(game, d, you, &[c], PutCards::Battlefield) {
            return None;
        }
        if game.obj(c).zone == Zone::Battlefield { Some(c) } else { None }
    } else {
        None
    };

    let attachments: Vec<ObjId> = cx.objs(1).into_iter().filter(|&c| game.obj(c).zone == Zone::Graveyard).collect();
    if attachments.is_empty() {
        return Some(());
    }
    let mut legal_cards: Vec<ObjId> = Vec::new();
    for c in attachments {
        if game.obj(c).def.has_subtype("Equipment") {
            legal_cards.push(c);
        } else if game.obj(c).def.has_subtype("Aura") {
            if let Some(perm) = creature_perm {
                let can_attach = !game.protected_from(perm, c)
                    && match game.obj(c).def.spell.targets.first() {
                        Some(TargetDef::TargetPermanent { filter, .. }) => {
                            game.filter_matches(filter, you, Some(c), perm)
                        }
                        _ => false,
                    };
                if can_attach {
                    legal_cards.push(c);
                }
            }
        }
    }
    for card in legal_cards {
        if game.obj(card).zone != Zone::Graveyard {
            continue;
        }
        if let Some(perm) = creature_perm {
            if game.obj(perm).zone == Zone::Battlefield && !game.protected_from(perm, card) {
                let perm_zcc = game.obj(perm).zcc;
                game.attach_entering = Some((card, perm, perm_zcc));
            }
        }
        let ok = put_cards(game, d, you, &[card], PutCards::Battlefield);
        if game.attach_entering.is_some_and(|(a, _, _)| a == card) {
            game.attach_entering = None;
        }
        if !ok {
            return None;
        }
    }
    Some(())
}
