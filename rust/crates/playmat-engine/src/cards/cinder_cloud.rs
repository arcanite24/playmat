//! Cinder Cloud: "Destroy target creature. If a white creature dies this way, Cinder Cloud deals damage to that
//! creature's controller equal to the creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CinderCloud.CinderCloudEffect", apply)];

/// Destroys the target creature. If it was white and actually moved to a graveyard from the battlefield, deals damage
/// equal to its power to its controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.obj(0) else { return Some(()) };
    if game.obj(p).zone != Zone::Battlefield || game.obj(p).phased_out {
        return Some(());
    }
    let ctrl = game.obj(p).controller;
    let is_white = game.colors(p) == vec![Color::W];
    let power = game.power_toughness(p).0;
    let zcc = game.obj(p).zcc;
    destroy(game, p);
    let died = game.obj(p).zone == Zone::Graveyard && game.obj(p).zcc == zcc + 1;
    if died && is_white && power > 0 {
        deal_damage(game, cx.source_id(), Target::Player(ctrl), power, false);
    }
    Some(())
}
