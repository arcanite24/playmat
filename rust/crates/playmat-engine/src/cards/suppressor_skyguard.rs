//! Suppressor Skyguard: "Flying. Whenever a player attacks you, if that player has another opponent who isn't being
//! attacked, prevent all combat damage that would be dealt to you this combat."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SuppressorSkyguard.SuppressorSkyguardTriggerAttackYou",
    "new AttacksYouTriggeredAbility(new PreventDamageToControllerEffect(Duration.EndOfCombat, true, false, Integer.MAX_VALUE), false)",
    check,
)];

/// Intervening-if: the active player has at least one opponent who isn't being attacked this combat.
fn check(game: &Game, item: &StackItem) -> bool {
    let Some(attacker) = game.active else { return false };
    if attacker == item.controller {
        return false;
    }
    let opponents = game.opponents_of(attacker);
    opponents.iter().any(|&opp| !game.battlefield.iter().any(|&id| game.obj(id).attacking == Some(opp)))
}
