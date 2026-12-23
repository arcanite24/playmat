//! Not of This World: "Counter target spell or ability that targets a permanent you control. Not of This World costs
//! {7} less to cast if it targets a spell or ability that targets a creature you control with power 7 or greater."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("NotOfThisWorld.NotOfThisWorldCondition", cond)];

fn cond(game: &Game, you: Seat, src: ObjId) -> bool {
    let Some(source_item) = game.stack.iter().rev().find(|i| i.card == src) else {
        return false;
    };
    let Some(Target::Obj(target_id)) = source_item.targets.iter().flatten().next().copied() else {
        return false;
    };
    let Some(target_item) = game.stack.iter().rev().find(|i| i.card == target_id) else {
        return false;
    };
    target_item.targets.iter().flatten().any(|t| match *t {
        Target::Obj(perm) => {
            let o = game.obj(perm);
            o.controller == you
                && game.has_type(perm, CardType::Creature)
                && (if o.zone == Zone::Battlefield {
                    game.power_toughness(perm).0 >= 7
                } else {
                    o.power_lki.unwrap_or(o.def.power) >= 7
                })
        }
        Target::Player(_) => false,
    })
}
