//! Portent of Calamity: "Reveal the top X cards of your library. For each card type, you may exile a card of that type
//! from among them. Put the rest into your graveyard. You may cast a spell from among the exiled cards without paying
//! its mana cost if you exiled four or more cards this way. Then put the rest of the exiled cards into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PortentOfCalamity.PortentOfCalamityEffect", apply)];

/// Reveals the top X cards of your library, lets you exile up to one card for each card type (bipartite assignment
/// matching `CardTypeAssignment`), puts the rest into your graveyard, optionally lets you cast one exiled card without
/// paying its mana cost if four or more cards were exiled, and puts the remaining exiled cards into your hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x.max(0) as usize;
    let cards: Vec<ObjId> = game.player(you).library.iter().take(x).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    let shown: Vec<(ObjId, Zone)> = cards.iter().map(|c| (*c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    let mut chosen: Vec<ObjId> = Vec::new();
    loop {
        let possible: Vec<ObjId> = cards
            .iter()
            .copied()
            .filter(|c| {
                !chosen.contains(c) && {
                    let mut with = chosen.clone();
                    with.push(*c);
                    distinct_card_types(game, &with)
                }
            })
            .collect();
        match ask(game, d, you, &Query::Cards { objs: possible.clone(), required: false }) {
            Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
            Answer::Obj(o) if possible.contains(&o) => {
                chosen.push(o);
                let more = cards.iter().any(|c| {
                    !chosen.contains(c) && {
                        let mut with = chosen.clone();
                        with.push(*c);
                        distinct_card_types(game, &with)
                    }
                });
                if !more {
                    break;
                }
            }
            Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
            Answer::Stop => return None,
            _ => break,
        }
        if d.stopped() {
            return None;
        }
    }
    for &c in &chosen {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Exile);
        }
    }
    for &c in &cards {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Graveyard);
        }
    }
    if chosen.len() >= 4 {
        let in_exile: Vec<ObjId> = chosen.iter().copied().filter(|c| game.obj(*c).zone == Zone::Exile).collect();
        let picked = choose_cards(game, d, you, &in_exile, &in_exile, 0, 1, "card to cast without paying its mana cost")?;
        if let Some(&card) = picked.first() {
            let cast_eff = EffectDef::MayCastTargetCardEffect { any_mana: false, free: true, then_exile: false };
            cx.run_on(game, d, &[cast_eff], vec![Target::Obj(card)]);
            if d.stopped() {
                return None;
            }
        }
    }
    for c in chosen {
        if game.obj(c).zone == Zone::Exile {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
