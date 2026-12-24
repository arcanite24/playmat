//! Deliver from Chaos: "Exile target artifact or creature. Create X 1/1 colorless Borg artifact creature tokens,
//! where X is that permanent's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("DeliverFromChaosValue", target_mana_value)];

fn target_mana_value(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.resolving_item
        .as_ref()
        .and_then(|item| item.targets.first())
        .and_then(|targets| targets.first())
        .and_then(|target| match target {
            Target::Obj(id) => Some(game.obj(*id).def.mana_value() as i32),
            Target::Player(_) => None,
        })
        .unwrap_or(0)
}
