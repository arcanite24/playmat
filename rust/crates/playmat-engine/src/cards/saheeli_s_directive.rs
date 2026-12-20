//! Saheeli's Directive: "Improvise. Reveal the top X cards of your library. You may put any number of artifact cards
//! with mana value X or less from among them onto the battlefield. Then put all cards revealed this way that weren't
//! put onto the battlefield into your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SaheelisDirective.SaheelisDirectiveEffect", apply)];

/// Reveals the top X cards of the controller's library, puts any chosen artifact cards with mana value X or less onto
/// the battlefield, and puts the rest into the graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x.max(0);
    let cards: Vec<ObjId> = game.player(you).library.iter().take(x as usize).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    let shown = cards.iter().map(|&c| (c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    let possible: Vec<ObjId> = cards
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Artifact) && (game.obj(c).def.mana_value() as i32) <= x)
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &cards, &possible, 0, usize::MAX, &rule)?;
    let rest: Vec<ObjId> = cards.iter().copied().filter(|c| !chosen.contains(c)).collect();
    if !put_cards(game, d, you, &chosen, crate::card::PutCards::Battlefield)
        || !put_cards(game, d, you, &rest, crate::card::PutCards::Graveyard)
    {
        return None;
    }
    Some(())
}
