//! Rowan's Talent: "Enchant planeswalker. Enchanted planeswalker has '[+1]: Up to one target creature gets +2/+0 and
//! gains first strike and trample until end of turn.' Whenever you activate a loyalty ability of enchanted planeswalker,
//! copy that ability. You may choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "RowansTalent.RowansTalentTriggeredAbility",
    "new ActivatePlaneswalkerLoyaltyAbilityTriggeredAbility(new CopyStackObjectEffect(), SetTargetPointer.SPELL)",
    enchanted_pw,
)];

/// Checks that the loyalty ability activated was of the planeswalker this Aura enchants; returns true on resolution
/// so the trigger still resolves if the Aura leaves the battlefield in response.
fn enchanted_pw(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(Target::Obj(pw)) = t.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    game.attached(t.card) == Some(pw)
}
