//! Elspeth's Talent: "Enchant planeswalker. Enchanted planeswalker has '[+1]: Create three 1/1 white Soldier creature
//! tokens.' Whenever you activate a loyalty ability of enchanted planeswalker, creatures you control get +2/+2 and gain
//! vigilance until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ElspethsTalent.ElspethsTalentTriggeredAbility",
    "new ActivatePlaneswalkerLoyaltyAbilityTriggeredAbility(new BoostControlledEffect(2, 2, Duration.EndOfTurn), SetTargetPointer.SPELL)",
    enchanted_pw,
)];

/// Checks that the loyalty ability activated was of the planeswalker this Aura enchants; returns true on resolution
/// so the trigger still resolves if the Aura leaves the battlefield in response.
fn enchanted_pw(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(Target::Obj(pw)) = t.targets.first().and_then(|g| g.first()).copied() else { return false };
    game.attached(t.card) == Some(pw)
}
