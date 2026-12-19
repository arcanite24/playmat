//! Barrin's Spite: "Choose two target creatures controlled by the same player. Their controller chooses and
//! sacrifices one of them. Return the other to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BarrinsSpite.BarrinsSpiteEffect", apply)];

/// If only one target remains, its controller sacrifices it. If two remain, their controller chooses which to
/// sacrifice and the other returns to its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let perms: Vec<ObjId> = cx.objs(0).into_iter().filter(|&id| game.obj(id).zone == Zone::Battlefield).collect();
    let Some(&perm1) = perms.first() else {
        return Some(());
    };
    if perms.len() == 1 {
        sacrifice(game, perm1);
        return Some(());
    }
    let perm2 = perms[1];
    let player = game.obj(perm1).controller;
    let name1 = game.obj(perm1).name().to_string();
    let name2 = game.obj(perm2).name().to_string();
    let msg = format!(
        "Choose which permanent to sacrifice (Yes: {name1}, No: {name2}). The other will be returned to your hand."
    );
    if !choose_use(game, d, player, &msg)? {
        sacrifice(game, perm1);
        if game.obj(perm2).zone == Zone::Battlefield {
            game.move_to(perm2, Zone::Hand);
        }
    } else {
        sacrifice(game, perm2);
        if game.obj(perm1).zone == Zone::Battlefield {
            game.move_to(perm1, Zone::Hand);
        }
    }
    Some(())
}
