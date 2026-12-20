//! Sparksmith: "{T}: Sparksmith deals X damage to target creature and X damage to you, where X is the number of
//! Goblins on the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Sparksmith.SparksmithEffect", apply)];

/// Deals damage equal to the number of Goblins on the battlefield to the targeted creature and to the controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = game.battlefield.iter().filter(|&&p| game.has_subtype(p, "Goblin")).count() as i32;
    let src = cx.source_id();
    if let Some(target) = cx.obj(0) {
        if game.obj(target).zone == Zone::Battlefield {
            deal_damage(game, src, Target::Obj(target), amount, false);
        }
    }
    deal_damage(game, src, Target::Player(cx.controller()), amount, false);
    Some(())
}
