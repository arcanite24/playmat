//! Helm of Obedience: "{X}, {T}: Target opponent mills a card, then repeats this process until a creature card or
//! X cards have been put into their graveyard this way, whichever comes first. If one or more creature cards were
//! put into that graveyard this way, sacrifice Helm of Obedience and put one of them onto the battlefield under your
//! control. X can't be 0."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HelmOfObedience.HelmOfObedienceEffect", apply)];

/// Mills target opponent one card at a time until a creature card or X cards are put into their graveyard, then
/// sacrifices this artifact and puts one of those creature cards onto the battlefield under your control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let max = cx.item.x;
    if max < 1 {
        return Some(());
    }
    let mut milled: Vec<ObjId> = Vec::new();
    while let Some(c) = game.player(opp).library.first().copied() {
        note(game, EventKind::Milled, Some(opp), None, None, 1);
        game.move_to(c, Zone::Graveyard);
        milled.push(c);
        milled.retain(|&id| game.obj(id).zone == Zone::Graveyard);
        let has_creature = milled.iter().any(|&id| game.has_type(id, CardType::Creature));
        if milled.len() >= max as usize || has_creature {
            break;
        }
    }
    let creatures: Vec<ObjId> =
        milled.iter().copied().filter(|&id| game.has_type(id, CardType::Creature)).collect();
    let chosen = match creatures.len() {
        0 => return Some(()),
        1 => Some(creatures[0]),
        _ => {
            let rule = item_rule(game, cx.item);
            choose_cards(game, d, you, &milled, &creatures, 1, 1, &rule)?.first().copied()
        }
    };
    if cx.source_on_battlefield(game) {
        sacrifice(game, cx.source_id());
    }
    if let Some(card) = chosen {
        if game.obj(card).zone == Zone::Graveyard && !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
            return None;
        }
    }
    Some(())
}
