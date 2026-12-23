//! Enfys Nest: "Whenever Enfys Nest enters the battlefield, you may exile target creature an opponent controls. If you
//! do, that player gains life equal to that creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EnfysNest.EnfysNestEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = game.obj(target).controller;
    let power = game.power_toughness(target).0;
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone == Zone::Exile {
        gain_life(game, controller, power);
    }
    Some(())
}
