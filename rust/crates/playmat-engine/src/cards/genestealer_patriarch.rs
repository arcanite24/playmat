//! Genestealer Patriarch: "Genestealer's Kiss: Whenever Genestealer Patriarch attacks, put an infection counter on
//! target creature defending player controls. Children of the Cult: Whenever a creature with an infection counter on it
//! dies, you create a token that's a copy of that creature, except it's a Tyranid in addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GenestealerPatriarch.GenestealerPatriarchCloneEffect", clone_dead_creature)];

/// Creates a token copy of the creature that died, adding the Tyranid subtype.
fn clone_dead_creature(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((died, _)) = cx.item.died else { return Some(()) };
    let you = cx.controller();
    let mods = |def: &mut CardDef| {
        if !def.subtypes.iter().any(|s| s == "Tyranid") {
            def.subtypes.push("Tyranid".into());
        }
    };
    token_copy_modified(game, d, died, you, 1, &mods);
    if d.stopped() {
        return None;
    }
    Some(())
}
