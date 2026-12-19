//! Cabal Therapy: "Choose a nonland card name. Target player reveals their hand and discards all cards with that
//! name."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CabalTherapy.CabalTherapyEffect", apply)];

/// Reveals the target player's hand and discards every card matching the name chosen by `ChooseACardNameEffect`.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let name = game
        .obj(src)
        .chosen_name
        .clone()
        .or_else(|| game.names_chosen.iter().rev().find(|(s, _)| *s == src).map(|(_, n)| n.clone()));
    let Some(name) = name else { return Some(()) };
    let hand = game.player(target_player).hand.clone();
    if !hand.is_empty() {
        let zcc = game.obj(src).zcc;
        let shown: Vec<(ObjId, Zone)> = hand.iter().map(|c| (*c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    }
    if name.is_empty() {
        return Some(());
    }
    let to_discard: Vec<ObjId> = hand.into_iter().filter(|c| game.obj(*c).def.name == name).collect();
    if !to_discard.is_empty() {
        for c in to_discard {
            discard_card(game, target_player, c);
        }
        game.discarded_cards();
    }
    Some(())
}
