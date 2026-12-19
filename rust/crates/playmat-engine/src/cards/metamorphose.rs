//! Metamorphose: "Put target permanent an opponent controls on top of its owner's library. That opponent may put an
//! artifact, creature, enchantment, or land card from their hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Metamorphose.MetamorphoseEffect", apply)];

/// Lets the targeted permanent's controller put an artifact, creature, enchantment, or land card from their hand onto
/// the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let opp = game.obj(target).controller;
    if game.player(opp).lost {
        return Some(());
    }
    let prompt = "Put an artifact, creature, enchantment, or land card onto the battlefield?";
    if !choose_use(game, d, opp, prompt)? {
        return Some(());
    }
    let hand = game.player(opp).hand.clone();
    let eligible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| {
            game.has_type(c, CardType::Artifact)
                || game.has_type(c, CardType::Creature)
                || game.has_type(c, CardType::Enchantment)
                || game.has_type(c, CardType::Land)
        })
        .collect();
    if eligible.is_empty() {
        return Some(());
    }
    if let Some(&card) = choose_cards(
        game,
        d,
        opp,
        &hand,
        &eligible,
        0,
        1,
        "artifact, creature, enchantment, or land card",
    )?
    .first()
    {
        put_onto_battlefield(game, d, card, opp);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
