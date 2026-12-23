//! Nix: "Counter target spell if no mana was spent to cast it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("Nix.NoManaSpentToCastTargetCondition", check)];

fn check(game: &Game, _you: Seat, _source: ObjId) -> bool {
    let Some(Target::Obj(spell)) = game
        .resolving_item
        .as_ref()
        .and_then(|i| i.targets.first()?.first().copied())
    else {
        return false;
    };
    game.obj(spell).mana_spent == 0
}
