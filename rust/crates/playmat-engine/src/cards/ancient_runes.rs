//! Ancient Runes: "At the beginning of each player's upkeep, Ancient Runes deals damage to that player equal to the
//! number of artifacts they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AncientRunes.AncientRunesDamageTargetEffect", apply)];

/// Deal damage to the targeted player equal to the number of active artifacts they control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0).or(game.active) else { return Some(()) };
    let damage = game
        .battlefield
        .iter()
        .filter(|&&o| {
            let obj = game.obj(o);
            obj.controller == p && !obj.phased_out && game.has_type(o, CardType::Artifact)
        })
        .count() as i32;
    if damage > 0 {
        deal_damage(game, cx.source_id(), Target::Player(p), damage, false);
    }
    Some(())
}
