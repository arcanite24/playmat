//! Aloy, Savior of Meridian: "Whenever one or more artifact creatures you control attack, discover X, where X is the
//! greatest power among them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AloySaviorOfMeridian.AloySaviorOfMeridianEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut max_power: Option<i32> = None;
    let group = cx.item.targets.first().map(|v| v.as_slice()).unwrap_or(&[]);
    let zccs = cx.item.target_zcc.first().map(|v| v.as_slice()).unwrap_or(&[]);
    for (i, t) in group.iter().enumerate() {
        let Target::Obj(id) = *t else { continue };
        let zcc = zccs.get(i).copied();
        let o = game.obj(id);
        let power = if o.zone == Zone::Battlefield && zcc.is_none_or(|z| o.zcc == z) {
            Some(game.power_toughness(id).0)
        } else if zcc.is_some_and(|z| o.zcc == z + 1) {
            o.power_lki
        } else {
            None
        };
        if let Some(p) = power {
            max_power = Some(max_power.map_or(p, |m| m.max(p)));
        }
    }
    let power = max_power.unwrap_or(0);
    if !discover(game, d, cx.controller(), power) {
        return None;
    }
    Some(())
}
