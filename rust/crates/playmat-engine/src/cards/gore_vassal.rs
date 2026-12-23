//! Gore Vassal: "Sacrifice Gore Vassal: Put a -1/-1 counter on target creature. Then if that creature's toughness
//! is 1 or greater, regenerate it." (`GoreVassalEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GoreVassal.GoreVassalEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    if game.power_toughness(target).1 >= 1 {
        game.obj_mut(target).regen_shields += 1;
    }
    Some(())
}
