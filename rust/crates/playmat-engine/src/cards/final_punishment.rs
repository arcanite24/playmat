//! Final Punishment: the damage dealt to its targeted player this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("FinalPunishment.FinalPunishmentAmount", damage_received)];

fn damage_received(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(Target::Player(player)) =
        game.resolving_item.as_ref().and_then(|item| item.targets.first()?.first().copied())
    else {
        return 0;
    };
    game.watch.damage.iter().filter(|damage| damage.to == Target::Player(player)).map(|damage| damage.amount).sum()
}
