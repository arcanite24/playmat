//! Gamorrean Prison Guard: "Whenever a creature enters under an opponent's control, Gamorrean Prison Guard fights
//! that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GamorreanPrisonGuard.GamorreanPrisonGuardEffect", apply)];

/// Gamorrean Prison Guard fights the entering creature if both are still creatures on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let a = cx.source_id();
    let Some(b) = cx.item.entering.or_else(|| cx.obj(0)) else {
        return Some(());
    };
    if cx.source_on_battlefield(game)
        && game.obj(b).zone == Zone::Battlefield
        && game.has_type(a, CardType::Creature)
        && game.has_type(b, CardType::Creature)
    {
        let pb = game.power_toughness(b).0;
        let pa = game.power_toughness(a).0;
        deal_damage(game, b, Target::Obj(a), pb, false);
        deal_damage(game, a, Target::Obj(b), pa, false);
        fire_fight_triggers(game, a, b);
    }
    Some(())
}
