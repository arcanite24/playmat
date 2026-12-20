//! Theoretical Duplication: "Whenever a nontoken creature enters the battlefield under an opponent's control this
//! turn, create a token that's a copy of that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TheoreticalDuplication.TheoreticalDuplicationTriggeredAbility",
    "new EntersBattlefieldOpponentTriggeredAbility(Zone.BATTLEFIELD, new CreateTokenCopyTargetEffect(true), StaticFilters.FILTER_PERMANENT_CREATURE, false, SetTargetPointer.PERMANENT)",
    nontoken_entering,
)];

/// `ENTERS_THE_BATTLEFIELD` for a nontoken creature under an opponent's control (`token` does not change if it leaves
/// the battlefield before resolution).
fn nontoken_entering(game: &Game, t: &StackItem) -> bool {
    t.entering.is_some_and(|e| !game.obj(e).token)
}
