//! Woeleecher: "{W}, {T}: Remove a -1/-1 counter from target creature. If you do, you gain 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Woeleecher.WoeleecherEffect", apply)];

/// Removes one -1/-1 counter from the targeted creature and, if one was removed, gains 2 life for the controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let before = game.obj(target).counter("-1/-1");
    if before <= 0 {
        return Some(());
    }
    if let Some((_, count)) = game.obj_mut(target).counters.iter_mut().find(|(n, _)| n == "-1/-1") {
        *count -= 1;
    }
    game.obj_mut(target).counters.retain(|(_, k)| *k > 0);
    if game.obj(target).counter("-1/-1") < before {
        gain_life(game, cx.controller(), 2);
    }
    Some(())
}
