//! Cephalid Snitch: "Sacrifice Cephalid Snitch: Target creature loses protection from black until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CephalidSnitch.CephalidSnitchEffect", apply)];

fn apply(game: &mut Game, _: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let turn = game.turn;
    game.lost_until_eot.retain(|(_, _, _, t)| *t == turn);
    game.lost_until_eot.push((target, zcc, AbilityDef::ProtectionFromColorAbility { c: Color::B }, turn));
    Some(())
}
