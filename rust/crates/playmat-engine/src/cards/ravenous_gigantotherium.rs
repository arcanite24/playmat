//! Ravenous Gigantotherium: "When Ravenous Gigantotherium enters the battlefield, it deals X damage divided as you
//! choose among up to X target creatures, where X is its power. Each of those creatures deals damage equal to its
//! power to Ravenous Gigantotherium."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RavenousGigantotherium.RavenousGigantotheriumEffect", apply)];

/// Each targeted creature still on the battlefield deals damage equal to its power to Ravenous Gigantotherium.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    for creature in cx.objs(0) {
        if game.obj(creature).zone != Zone::Battlefield || game.obj(creature).phased_out {
            continue;
        }
        let power = game.power_toughness(creature).0;
        if power > 0 {
            deal_damage(game, creature, Target::Obj(src), power, false);
        }
    }
    Some(())
}
