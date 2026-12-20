//! Septic Rats: "Infect. Whenever Septic Rats attacks, if defending player is poisoned, it gets +1/+1 until end of
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SepticRats.SepticRatsTriggeredAbility",
    "new AttacksTriggeredAbility(new BoostSourceEffect(1, 1, Duration.EndOfTurn), false)",
    defending_player_poisoned,
)];

/// Matches `SepticRatsTriggeredAbility.checkTrigger`: this attacks a defending player with one or more poison
/// counters. Checked as it triggers only, matching Java (not an intervening "if").
fn defending_player_poisoned(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(def) = game.obj(item.card).attacking else { return false };
    game.player(def).counters.iter().filter(|(k, _)| k == "poison").map(|(_, c)| *c).sum::<i32>() > 0
}
