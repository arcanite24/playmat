//! Gift of Perfection: "Each opponent reveals cards from the top of their library until they reveal a creature card.
//! Assimilate one of the creature cards revealed this way. Then each opponent puts the other cards they revealed this
//! way on the bottom of their library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GiftOfPerfection.GiftOfPerfectionEffect", apply)];

/// Reveals from each opponent's library until a creature card, assimilates one chosen creature card, and puts the
/// rest on the bottom of each opponent's library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_zcc = game.obj(src).zcc;
    let mut revealed_by_opp: Vec<(Seat, Vec<ObjId>)> = Vec::new();
    let mut revealed_creatures: Vec<ObjId> = Vec::new();

    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if p == you || game.player(p).lost {
            continue;
        }
        let mut revealed: Vec<ObjId> = Vec::new();
        let lib = game.player(p).library.clone();
        for card in lib {
            revealed.push(card);
            if game.has_type(card, CardType::Creature) {
                revealed_creatures.push(card);
                break;
            }
        }
        if !revealed.is_empty() {
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc: src_zcc,
                paren: false,
                cards: revealed.iter().map(|c| (*c, Zone::Library)).collect(),
            });
            revealed_by_opp.push((p, revealed));
        }
    }

    if revealed_by_opp.is_empty() {
        return Some(());
    }

    let chosen = match revealed_creatures.len() {
        0 => None,
        1 => Some(revealed_creatures[0]),
        _ => choose_cards(game, d, you, &revealed_creatures, &revealed_creatures, 1, 1, "to assimilate")?
            .first()
            .copied(),
    };

    if let Some(card) = chosen {
        let owner = game.obj(card).owner;
        if let Some((_, list)) = revealed_by_opp.iter_mut().find(|(p, _)| *p == owner) {
            list.retain(|&c| c != card);
        }
        enter_battlefield(game, d, card, you, false);
        if d.stopped() {
            return None;
        }
        if game.obj(card).zone == Zone::Battlefield {
            let o = game.obj_mut(card);
            if o.printed_def.is_none() {
                o.printed_def = Some(o.def.clone());
            }
            let mut def = (*o.def).clone();
            if !def.types.contains(&CardType::Artifact) {
                def.types.push(CardType::Artifact);
            }
            if !def.types.contains(&CardType::Creature) {
                def.types.push(CardType::Creature);
            }
            def.all_creature_types = false;
            o.def = Arc::new(def);
            o.creature_types = Some(vec!["Borg".into()]);
            put_counters(game, card, "+1/+1", 1, you);
        }
    }

    for (opp, list) in revealed_by_opp {
        let rest: Vec<ObjId> = list.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
        if !rest.is_empty() && !put_on_library(game, d, opp, &rest, false, false) {
            return None;
        }
    }
    Some(())
}
