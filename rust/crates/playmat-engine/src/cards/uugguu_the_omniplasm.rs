//! Uugguu, the Omniplasm: "Whenever another nontoken Ooze creature you control dies, create two tokens that are copies
//! of that creature, except they're 2/2 and they aren't legendary."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UugguuTheOmniplasm.UugguuTheOmniplasmEffect", apply)];

/// Creates two token copies of the creature that died, except they are 2/2 and not legendary.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0).or_else(|| cx.item.died.map(|(o, _)| o)) else {
        return Some(());
    };
    token_copy_modified(game, d, creature, cx.controller(), 2, &|def| {
        def.remove_pt_cda();
        def.power = 2;
        def.toughness = 2;
        def.supertypes.retain(|s| s != "LEGENDARY");
    });
    Some(())
}
