//! Time Out: "Roll a six-sided die. Put target nonland permanent into its owner's library just beneath the top X cards
//! of that library, where X is the result."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TimeOut.TimeOutEffect", apply)];

/// Rolls a d6 and puts the targeted nonland permanent into its owner's library just beneath the top X cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let amount = roll_die(game, you, 6, src);
    if amount > 0 {
        cx.run(game, d, &[EffectDef::PutIntoLibraryNFromTopTargetEffect { n: (amount + 1) as usize }]);
    }
    Some(())
}
