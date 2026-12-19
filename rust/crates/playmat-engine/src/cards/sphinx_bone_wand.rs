//! Sphinx-Bone Wand: "Whenever you cast an instant or sorcery spell, you may put a charge counter on Sphinx-Bone
//! Wand. If you do, Sphinx-Bone Wand deals damage equal to the number of charge counters on it to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SphinxBoneWand.SphinxBoneWandEffect", apply)];

/// Puts a charge counter on Sphinx-Bone Wand if it is still on the battlefield, then deals damage equal to the number
/// of charge counters on it to the target.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let you = cx.controller();
    add_counters_by(game, src, "charge", 1, Some(you));
    let amount = game.obj(src).counters.iter().find(|(k, _)| k == "charge").map_or(0, |(_, n)| *n);
    if let Some(target) = cx.target(0) {
        deal_damage(game, src, target, amount, false);
    }
    Some(())
}
