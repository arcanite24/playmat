//! The Rack: "As The Rack enters, choose an opponent. At the beginning of the chosen player's upkeep, The Rack
//! deals X damage to that player, where X is 3 minus the number of cards in their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TheRack.TheRackTriggeredAbility",
        "new BeginningOfUpkeepTriggeredAbility(TargetController.ANY, new TheRackEffect(), false)",
        is_chosen_player,
    ),
    Handler::effect("TheRack.TheRackEffect", apply),
];

fn is_chosen_player(game: &Game, item: &StackItem) -> bool {
    let Some(chosen) = game.obj(item.card).chosen_player else {
        return false;
    };
    game.active == Some(chosen)
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(chosen) = game.obj(cx.source_id()).chosen_player else {
        return Some(());
    };
    let dmg = 3 - game.player(chosen).hand.len() as i32;
    if dmg > 0 {
        deal_damage(game, cx.source_id(), Target::Player(chosen), dmg, false);
    }
    Some(())
}
