//! Dionus, Elvish Archdruid: "Elves you control have 'Whenever this creature becomes tapped during your turn,
//! untap it and put a +1/+1 counter on it. This ability triggers only once each turn.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "DionusElvishArchdruid.DionusTriggeredAbility",
    r#"new BecomesTappedSourceTriggeredAbility(new UntapSourceEffect().setText("untap it"), false).setTriggersLimitEachTurn(1)"#,
    during_your_turn,
)];

fn during_your_turn(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.active == Some(item.controller)
}
