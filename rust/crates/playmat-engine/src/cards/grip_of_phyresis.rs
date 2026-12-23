//! Grip of Phyresis: "Gain control of target Equipment, then create a 0/0 black Germ creature token and attach that
//! Equipment to it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GripOfPhyresis.GripOfPhyresisEffect", apply).tokens(&["PhyrexianGermToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(equipment) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(equipment).zone != Zone::Battlefield {
        return Some(());
    }
    let eq_zcc = game.obj(equipment).zcc;
    let before: Vec<ObjId> = game.battlefield.to_vec();
    cx.create_tokens(game, d, &cx.tokens[0], 1);
    let germ = game.battlefield.iter().copied().find(|id| !before.contains(id));
    if let Some(germ_id) = germ {
        if game.obj(equipment).zone == Zone::Battlefield
            && game.obj(equipment).zcc == eq_zcc
            && game.obj(germ_id).zone == Zone::Battlefield
        {
            let gz = game.obj(germ_id).zcc;
            game.attach_to(equipment, germ_id, gz);
        }
    }
    Some(())
}
