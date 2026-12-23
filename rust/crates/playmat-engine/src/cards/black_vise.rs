//! Black Vise:
//! - "As Black Vise enters, choose an opponent."
//! - "At the beginning of the chosen player's upkeep, Black Vise deals X damage to that player, where X is the number
//!   of cards in their hand minus 4."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "BlackVise.BlackViseTriggeredAbility",
        "new BeginningOfUpkeepTriggeredAbility(TargetController.ANY, new BlackViseEffect(), false)",
        is_chosen_player,
    ),
    Handler::effect("BlackVise.BlackViseEffect", apply),
];

fn is_chosen_player(game: &Game, t: &StackItem) -> bool {
    game.active.is_some() && game.obj(t.card).chosen_player == game.active
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(chosen) = game.obj(cx.source_id()).chosen_player else {
        return Some(());
    };
    let damage = game.player(chosen).hand.len() as i32 - 4;
    if damage > 0 {
        deal_damage(game, cx.source_id(), Target::Player(chosen), damage, false);
    }
    Some(())
}
