//! Murderous Redcap: "When Murderous Redcap enters the battlefield, it deals damage equal to its power to any target.
//! Persist"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MurderousRedcap.MurderousRedcapEffect", apply)];

/// Deals damage equal to Murderous Redcap's power (using last-known power if it left the battlefield) to any target.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.target(0) else {
        return Some(());
    };
    let (src, src_zcc) = cx.source;
    let o = game.obj(src);
    let power = if o.zone == Zone::Battlefield && o.zcc == src_zcc {
        game.power_toughness(src).0
    } else {
        o.power_lki.unwrap_or(o.def.power)
    };
    match target {
        Target::Obj(id) if game.obj(id).zone == Zone::Battlefield => {
            deal_damage(game, src, Target::Obj(id), power, false);
        }
        Target::Player(p) => {
            deal_damage(game, src, Target::Player(p), power, false);
        }
        _ => {}
    }
    Some(())
}
