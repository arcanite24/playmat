//! Mists of Lorien: "Return target nonland permanent and each other nonland permanent with the same mana value as
//! that permanent to their owners' hands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MistsOfLorien.MistsOfLorienEffect", apply)];

/// Returns all nonland permanents sharing the targeted permanent's mana value to their owners' hands.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let mv = game.obj(target).def.mana_value();
    let bounce: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.has_type(id, CardType::Land) && game.obj(id).def.mana_value() == mv)
        .collect();
    for id in bounce {
        if game.obj(id).zone == Zone::Battlefield {
            game.move_to(id, Zone::Hand);
        }
    }
    Some(())
}
