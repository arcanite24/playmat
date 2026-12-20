//! Warren Pilferers: "When Warren Pilferers enters, return target creature card from your graveyard to your hand. If
//! that card is a Goblin card, Warren Pilferers gains haste until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WarrenPilferers.WarrenPilferersReturnEffect", apply)];

/// Returns the target creature card from the graveyard to its owner's hand; if it is a Goblin card and the source is
/// still on the battlefield, grants haste to the source until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let is_goblin = game.has_subtype(card, "Goblin");
    game.move_to(card, Zone::Hand);
    if game.obj(card).zone == Zone::Hand && is_goblin && cx.source_on_battlefield(game) {
        grant(game, cx.source_id(), &AbilityDef::HasteAbility);
    }
    Some(())
}
