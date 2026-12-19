//! Conformer Shuriken: "Whenever this creature attacks, tap target creature defending player controls. If that
//! creature has greater power than this creature, put a number of +1/+1 counters on this creature equal to the
//! difference."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ConformerShuriken.ConformerShurikenEffect", apply)];

/// If the target creature's power exceeds the attacking creature's power, puts +1/+1 counters equal to the
/// difference on the attacking creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let src = cx.source_id();
    let diff = game.power_toughness(target).0 - game.power_toughness(src).0;
    if diff > 0 {
        add_counters_by(game, src, "+1/+1", diff, Some(cx.controller()));
    }
    Some(())
}
