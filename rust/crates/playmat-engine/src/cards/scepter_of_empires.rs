//! Scepter of Empires: "{T}: Scepter of Empires deals 1 damage to target player or planeswalker. It deals 3 damage
//! instead if you control artifacts named Crown of Empires and Throne of Empires."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScepterOfEmpires.ScepterOfEmpiresEffect", apply)];

/// Deals 3 damage if the controller controls both Throne of Empires and Crown of Empires, otherwise 1 damage.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut throne = false;
    let mut crown = false;
    for &p in game.battlefield.iter() {
        let o = game.obj(p);
        if o.controller != you {
            continue;
        }
        match o.name() {
            "Throne of Empires" => throne = true,
            "Crown of Empires" => crown = true,
            _ => {}
        }
        if throne && crown {
            break;
        }
    }
    let amount = if throne && crown { 3 } else { 1 };
    if let Some(target) = cx.target(0) {
        deal_damage(game, cx.source_id(), target, amount, false);
    }
    Some(())
}
