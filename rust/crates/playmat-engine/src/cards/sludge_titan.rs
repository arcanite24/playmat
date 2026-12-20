//! Sludge Titan: "Whenever this creature enters or attacks, mill five cards. You may put a creature card and/or a
//! land card from among them into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SludgeTitan.SludgeTitanEffect", apply)];

fn is_public(zone: Zone) -> bool {
    matches!(zone, Zone::Graveyard | Zone::Exile | Zone::Battlefield | Zone::Stack | Zone::Command)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    for c in &top {
        game.move_to(*c, Zone::Graveyard);
    }
    let mut cards: Vec<ObjId> = top.into_iter().filter(|c| is_public(game.obj(*c).zone)).collect();
    if cards.is_empty() {
        return Some(());
    }
    let possible: Vec<ObjId> = cards
        .iter()
        .copied()
        .filter(|c| game.has_type(*c, CardType::Creature) || game.has_type(*c, CardType::Land))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let mut chosen = choose_cards(game, d, you, &cards, &possible, 0, 1, &rule)?;
    if let Some(&first) = chosen.first() {
        let is_creature = game.has_type(first, CardType::Creature);
        let is_land = game.has_type(first, CardType::Land);
        cards.retain(|c| *c != first);
        let rest: Vec<ObjId> = cards
            .iter()
            .copied()
            .filter(|c| {
                let c_cr = game.has_type(*c, CardType::Creature);
                let c_ln = game.has_type(*c, CardType::Land);
                (is_creature && c_ln) || (is_land && c_cr)
            })
            .collect();
        if !rest.is_empty() {
            let second = choose_cards(game, d, you, &cards, &rest, 0, 1, &rule)?;
            chosen.extend(second);
        }
    }
    for c in chosen {
        if is_public(game.obj(c).zone) {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
