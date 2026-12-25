//! Canal Courier: "Whenever Canal Courier and another creature attack different players, Canal Courier can't be
//! blocked this combat."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "CanalCourier.CanalCourierTriggeredAbility",
    "new AttacksTriggeredAbility($0, false)",
    with_another_different_player,
)];

fn with_another_different_player(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let self_obj = game.obj(item.card);
    if self_obj.zone != Zone::Battlefield || self_obj.attacking_pw.is_some() {
        return false;
    }
    let Some(self_def) = self_obj.attacking else {
        return false;
    };
    game.battlefield.iter().copied().any(|id| {
        if id == item.card {
            return false;
        }
        let o = game.obj(id);
        // XMage's `CanalCourier.java` checks `attackedPlayer.getId().equals(attackedPlayer2.getId())` (missing `!`),
        // so it triggers when Canal Courier and another creature attack the same player.
        o.attacking_pw.is_none() && o.attacking.is_some_and(|d| d == self_def)
    })
}
