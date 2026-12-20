//! Underdark Rift: "{5}, {T}, Exile Underdark Rift: Roll a d10. Put target artifact, creature, or planeswalker into
//! its owner's library just beneath the top X cards of that library, where X is the result. Activate only as a
//! sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnderdarkRift.UnderdarkRiftEffect", apply)];

/// Rolls a d10 and puts the targeted permanent into its owner's library just beneath the top X cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let result = roll_die(game, you, 10, cx.source_id());
    cx.run(game, d, &[EffectDef::PutIntoLibraryNFromTopTargetEffect { n: (result + 1).max(1) as usize }]);
    if d.stopped() {
        return None;
    }
    Some(())
}
