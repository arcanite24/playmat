//! Command the Stage: "Create a 2/2 colorless Wizard Soldier creature token named Cadet, then put a +1/+1 counter on
//! each other Wizard token you control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("CommandTheStage.CommandTheStageEffect", apply).tokens(&["CadetToken"])];

/// Create the Cadet token, then put a +1/+1 counter on each Wizard token you control that was not created by it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let first = game.objs.len();
    cx.create_tokens(game, d, token, 1);
    if d.stopped() {
        return None;
    }
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            (o.0 as usize) < first
                && game.obj(o).controller == you
                && game.obj(o).token
                && game.has_subtype(o, "Wizard")
        })
        .collect();
    for o in others {
        put_counters(game, o, "+1/+1", 1, you);
    }
    Some(())
}
