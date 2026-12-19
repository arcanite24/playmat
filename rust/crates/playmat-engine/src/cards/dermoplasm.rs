//! Dermoplasm: "When Dermoplasm is turned face up, you may put a creature card with a morph ability from your hand
//! onto the battlefield face up. If you do, return Dermoplasm to its owner's hand."
//! Note: in XMage (`Dermoplasm.java:76`), `game.getPermanent(source.getId())` passes the ability ID rather than
//! `source.getSourceId()`, so Dermoplasm is never returned to hand in XMage.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Dermoplasm.DermoplasmEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    if !choose_use(game, d, controller, "Put a card from your hand onto the battlefield?")? {
        return Some(());
    }
    let hand = game.player(controller).hand.clone();
    let possible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|c| {
            let o = game.obj(*c);
            o.is(CardType::Creature) && o.def.abilities.iter().any(|a| matches!(a, AbilityDef::MorphAbility { .. }))
        })
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, controller, &hand, &possible, 1, 1, &rule)?;
    let Some(&c) = chosen.first() else { return Some(()) };
    if !put_cards(game, d, controller, &[c], crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}
