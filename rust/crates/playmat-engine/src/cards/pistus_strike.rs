//! Pistus Strike: "Destroy target creature with flying. Its controller gets a poison counter."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PistusStrike.PoisonControllerTargetCreatureEffect", apply)];

/// Gives a poison counter to the targeted creature's controller (using its last known controller if destroyed).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((target, target_zcc)) = cx
        .item
        .targets
        .iter()
        .enumerate()
        .find_map(|(gi, ts)| {
            ts.iter().enumerate().find_map(|(ti, t)| match t {
                Target::Obj(o) => {
                    let z = cx.item.target_zcc.get(gi).and_then(|zs| zs.get(ti)).copied();
                    Some((*o, z))
                }
                _ => None,
            })
        })
    else {
        return Some(());
    };
    let controller = if game.obj(target).zone == Zone::Battlefield {
        game.obj(target).controller
    } else {
        game.watch
            .left_battlefield
            .iter()
            .rev()
            .find(|l| l.id == target && target_zcc.is_none_or(|z| l.zcc == z))
            .map_or_else(|| game.obj(target).controller, |l| l.controller)
    };
    add_poison(game, controller, 1);
    Some(())
}
