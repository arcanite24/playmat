//! Tunnel Ignus: "Whenever a land enters under an opponent's control, if that player had another land enter under
//! their control this turn, Tunnel Ignus deals 3 damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TunnelIgnus.TunnelIgnusTriggeredAbility",
    "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new DamageTargetEffect(3), StaticFilters.FILTER_LAND, false, SetTargetPointer.PLAYER)",
    second_land_this_turn,
)];

/// True if the entering land entered under an opponent's control and that player had at least two lands enter the
/// battlefield under their control this turn.
fn second_land_this_turn(game: &Game, t: &StackItem) -> bool {
    let Some(Target::Player(opp)) = t.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    if opp == t.controller {
        return false;
    }
    let lands_entered = game
        .watch
        .entered_permanents
        .iter()
        .filter(|&&(id, _, ctrl)| ctrl == opp && game.obj(id).def.is(CardType::Land))
        .count();
    lands_entered >= 2
}
