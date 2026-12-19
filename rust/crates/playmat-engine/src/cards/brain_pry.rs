//! Brain Pry: "Choose a nonland card name. Target player reveals their hand. That player discards a card with that
//! name. If they can't, you draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BrainPry.BrainPryEffect", apply)];

/// Discards the first card in the target player's hand matching the named card, or draws a card if none matches,
/// then reveals the target player's hand to the controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let name = game
        .obj(src)
        .chosen_name
        .clone()
        .or_else(|| game.names_chosen.iter().rev().find(|(s, _)| *s == src).map(|(_, n)| n.clone()));
    let Some(name) = name else { return Some(()) };
    let hand = game.player(target_player).hand.clone();
    let mut has_discarded = false;
    for c in &hand {
        if game.obj(*c).def.name.eq_ignore_ascii_case(&name) {
            discard_card(game, target_player, *c);
            game.discarded_cards();
            has_discarded = true;
            break;
        }
    }
    if !has_discarded {
        draw(game, you, 1);
    }
    let remaining = game.player(target_player).hand.clone();
    if !remaining.is_empty() {
        let zcc = game.obj(src).zcc;
        let shown = remaining.iter().map(|c| (*c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    }
    Some(())
}
