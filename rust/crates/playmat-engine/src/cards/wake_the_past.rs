//! Wake the Past: "Return all artifact cards from your graveyard to the battlefield. They gain haste until end of
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WakeThePast.WakeThePastEffect", apply)];

/// Returns all artifact cards from the controller's graveyard to the battlefield and grants them haste until end of
/// turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Artifact))
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    put_cards(game, d, you, &cards, crate::card::PutCards::Battlefield);
    if d.stopped() {
        return None;
    }
    for card in cards {
        if game.obj(card).zone == Zone::Battlefield {
            grant(game, card, &AbilityDef::HasteAbility);
        }
    }
    Some(())
}
