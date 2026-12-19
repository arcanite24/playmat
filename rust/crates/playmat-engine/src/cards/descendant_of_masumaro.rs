//! Descendant of Masumaro: "At the beginning of your upkeep, put a +1/+1 counter on this creature for each card in
//! your hand, then remove a +1/+1 counter from this creature for each card in target opponent's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DescendantOfMasumaro.DescendantOfMasumaroEffect", apply)];

/// Adds +1/+1 counters equal to the controller's hand size, then removes +1/+1 counters equal to target opponent's hand
/// size.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let add = game.player(you).hand.len() as i32;
    if add > 0 {
        add_counters_by(game, src, "+1/+1", add, Some(you));
    }
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    if game.obj(src).zone == Zone::Battlefield {
        let rem = game.player(opp).hand.len() as i32;
        let have = game.obj(src).counter("+1/+1");
        let take = rem.min(have);
        if take > 0 {
            let ob = game.obj_mut(src);
            ob.add_counters("+1/+1", -take);
            ob.counters.retain(|(k, c)| k != "+1/+1" || *c > 0);
        }
    }
    Some(())
}
