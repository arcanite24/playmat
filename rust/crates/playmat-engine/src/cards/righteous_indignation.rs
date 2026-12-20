//! Righteous Indignation: "Whenever a creature blocks a black or red creature, the blocking creature gets +1/+1 until
//! end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "RighteousIndignation.RighteousIndignationTriggeredAbility",
    "new BlocksAllTriggeredAbility(new BoostTargetEffect(1, 1, Duration.EndOfTurn), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT)",
    blocks_black_or_red,
)];

/// Matches when the blocking creature is blocking at least one black or red creature.
/// Returns true on resolution so the boost still applies if the blocked creature leaves combat in response.
fn blocks_black_or_red(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(Target::Obj(blocker)) = t.targets.first().and_then(|g| g.first()) else {
        return false;
    };
    game.obj(*blocker).blocking.iter().any(|&blocked| {
        let colors = game.colors(blocked);
        colors.contains(&crate::card::Color::B) || colors.contains(&crate::card::Color::R)
    })
}
