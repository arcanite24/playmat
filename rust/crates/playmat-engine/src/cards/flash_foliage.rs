//! Flash Foliage: "Cast this spell only during combat after blockers are declared. Create a 1/1 green Saproling
//! creature token that's blocking target creature attacking you. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FlashFoliage.FlashFoliageEffect", apply).tokens(&["SaprolingToken"])];

/// Creates a 1/1 green Saproling token blocking the targeted attacking creature, even if it could not legally block.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let before = game.objs.len();
    cx.create_tokens(game, d, token, 1);
    if d.stopped() {
        return None;
    }
    let Some(attacker) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(attacker).zone != Zone::Battlefield || game.obj(attacker).attacking.is_none() {
        return Some(());
    }
    if !game.combat_groups.iter().any(|g| g.attacker == attacker) {
        return Some(());
    }
    for i in before..game.objs.len() {
        let tid = ObjId(i as u32);
        if game.obj(tid).token && game.obj(tid).zone == Zone::Battlefield {
            {
                let b = game.obj_mut(tid);
                b.blocking.push(attacker);
                b.blocks += 1;
            }
            {
                let a = game.obj_mut(attacker);
                a.blocked = true;
                if !a.blocked_by.contains(&tid) {
                    a.blocked_by.push(tid);
                }
            }
        }
    }
    Some(())
}
