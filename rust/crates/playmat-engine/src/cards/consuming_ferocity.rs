//! Consuming Ferocity: "At the beginning of your upkeep, put a +1/+0 counter on enchanted creature. If that creature
//! has three or more +1/+0 counters on it, it deals damage equal to its power to its controller, then destroy that
//! creature and it can't be regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ConsumingFerocity.ConsumingFerocityEffect", apply)];

/// If the enchanted creature (using LKI if the Aura left the battlefield) has three or more +1/+0 counters on it, it
/// deals damage equal to its power to its controller, then it is destroyed and can't be regenerated.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let attached = if cx.source_on_battlefield(game) {
        game.attached(src)
    } else {
        game.obj(src).lki_attached_to.and_then(|(to, zcc)| {
            let o = game.obj(to);
            (o.zone == Zone::Battlefield && o.zcc == zcc).then_some(to)
        })
    };
    let Some(creature) = attached else {
        return Some(());
    };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    if game.obj(creature).counter("+1/+0") > 2 {
        let power = game.power_toughness(creature).0;
        let creature_controller = game.obj(creature).controller;
        deal_damage(game, creature, Target::Player(creature_controller), power, false);
        destroy_with(game, creature, false);
    }
    Some(())
}
