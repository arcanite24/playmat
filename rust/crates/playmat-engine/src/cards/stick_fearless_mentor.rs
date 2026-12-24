//! Stick, Fearless Mentor: "First strike. Whenever a source you control deals damage to you, exile the top card of
//! your library. You may play it until the end of your next turn. This ability triggers only once each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "StickFearlessMentor.StickFearlessMentorTriggeredAbility",
    "new DamagedPlayerTriggeredAbility(new ExileTopXMayPlayUntilEffect(1, Duration.UntilEndOfYourNextTurn).withTextOptions(\"it\", true), false)",
    controlled_source_to_you,
)];

fn controlled_source_to_you(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    t.targets.first().and_then(|g| g.first()) == Some(&Target::Player(t.controller))
        && t.entering.is_some_and(|src| game.obj(src).controller == t.controller)
}
