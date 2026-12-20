//! Psychic Possession: "Enchant opponent. Skip your draw step. Whenever enchanted opponent draws a card, you may draw a
//! card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "PsychicPossession.PsychicPossessionTriggeredAbility",
    "new DrawCardOpponentTriggeredAbility(new DrawCardSourceControllerEffect(1), true, true)",
    enchanted_opponent_drew,
)];

/// `DREW_CARD` by the opponent this Aura enchants; returns true on resolution since Java has no intervening-if check.
fn enchanted_opponent_drew(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(Target::Player(drew)) = t.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    game.attached_player(t.card) == Some(drew)
}
