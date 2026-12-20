//! Anje Falkenrath: "Haste. {T}, Discard a card: Draw a card. Whenever you discard a card, if it has madness, untap
//! Anje Falkenrath."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "AnjeFalkenrath.AnjeFalkenrathTriggeredAbility",
    "new DiscardCardControllerTriggeredAbility(new UntapSourceEffect(), false)",
    discarded_has_madness,
)];

/// `DISCARDED_CARD` by you of a card with madness (`card.getAbilities(game).containsClass(MadnessAbility.class)`).
fn discarded_has_madness(game: &Game, t: &StackItem) -> bool {
    let Some(card) = t.discarded else { return false };
    game.obj(card).def.abilities.iter().any(|a| matches!(a, AbilityDef::MadnessAbility { .. }))
}
