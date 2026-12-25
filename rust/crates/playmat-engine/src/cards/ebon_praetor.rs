//! Ebon Praetor: "Sacrifice a creature: Remove a -2/-2 counter from Ebon Praetor. If the sacrificed creature was a
//! Thrull, put a +1/+0 counter on Ebon Praetor. Activate only during your upkeep and only once each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EbonPraetor.EbonPraetorEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(&sac) = cx.item.sacrificed.first() else {
        return Some(());
    };
    let o = game.obj(sac);
    let def = o.lki_def.as_ref().unwrap_or(&o.def);
    if def.has_subtype("Thrull") && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+0", 1, Some(cx.controller()));
    }
    Some(())
}
