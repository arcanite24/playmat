//! Foot Chopper: "Whenever equipped creature deals combat damage to a player, you may sacrifice it. If you do, draw
//! cards equal to its power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FootChopper.FootChopperEffect", apply)];

/// Offers to sacrifice the equipped creature; if sacrificed, draws cards equal to its power.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let eq = game.obj(cx.source_id());
    let attached = if eq.zone == Zone::Battlefield && eq.zcc == cx.source.1 {
        eq.attached_to
    } else {
        eq.lki_attached_to
    };
    let Some((attacker, zcc)) = attached else { return Some(()) };
    let atk = game.obj(attacker);
    if atk.zone != Zone::Battlefield || atk.zcc != zcc {
        return Some(());
    }
    let name = atk.name().to_string();
    let power = game.power_toughness(attacker).0;
    if !choose_use(game, d, you, &format!("Sacrifice {name}?"))? {
        return Some(());
    }
    sacrifice(game, attacker);
    if game.obj(attacker).zone != Zone::Battlefield || game.obj(attacker).zcc != zcc {
        dredge_or_draw(game, d, you, power.max(0) as usize);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
