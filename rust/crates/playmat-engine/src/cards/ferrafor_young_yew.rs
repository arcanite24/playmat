//! Ferrafor, Young Yew: the counters on creatures controlled by its targeted player.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("FerraforYoungYewValue", counters_on_creatures)];

fn counters_on_creatures(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(Target::Player(player)) =
        game.resolving_item.as_ref().and_then(|item| item.targets.first()?.first().copied())
    else {
        return 0;
    };
    game.battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == player && game.has_type(id, CardType::Creature))
        .flat_map(|&id| game.obj(id).counters.iter())
        .map(|(_, amount)| *amount)
        .sum()
}
