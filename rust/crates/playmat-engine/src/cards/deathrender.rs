//! Deathrender: "Whenever equipped creature dies, you may put a creature card from your hand onto the battlefield and
//! attach Deathrender to it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Deathrender.DeathrenderEffect", apply)];

/// Lets the controller choose up to one creature card in hand, puts it onto the battlefield, and attaches Deathrender
/// to it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let hand_creatures: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    let chosen = choose_cards(game, d, you, &hand_creatures, &hand_creatures, 0, 1, "creature card in hand")?;
    if let Some(card) = chosen.first().copied() {
        put_onto_battlefield(game, d, card, you);
        if game.obj(card).zone == Zone::Battlefield && cx.source_on_battlefield(game) {
            let zcc = game.obj(card).zcc;
            game.attach_to(cx.source_id(), card, zcc);
        }
    }
    Some(())
}
