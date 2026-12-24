//! Will of the Mardu: "Choose one. If you control a commander as you cast this spell, you may choose both instead.
//! * Create a number of 1/1 red Warrior creature tokens equal to the number of creatures target player controls.
//! * Will of the Mardu deals damage to target creature equal to the number of creatures you control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("WillOfTheMardu.WillOfTheMarduValue", target_player_creatures)];

/// Counts creatures controlled by the targeted player of the resolving spell.
fn target_player_creatures(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(Target::Player(p)) = game
        .resolving_item
        .as_ref()
        .and_then(|i| i.targets.first().and_then(|g| g.first().copied()))
    else {
        return 0;
    };
    game.battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == p && game.has_type(o, CardType::Creature))
        .count() as i32
}
