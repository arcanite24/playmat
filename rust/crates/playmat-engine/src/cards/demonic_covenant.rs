//! Demonic Covenant: "At the beginning of your end step, create a 5/5 black Demon creature token with flying, then
//! mill two cards. If two cards that share all their card types were milled this way, sacrifice Demonic Covenant."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DemonicCovenant.DemonicCovenantEffect", apply)];

fn shares_all_card_types(game: &Game, a: ObjId, b: ObjId) -> bool {
    let ta = &game.obj(a).def.types;
    let tb = &game.obj(b).def.types;
    ta.len() == tb.len() && ta.iter().all(|t| tb.contains(t))
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let milled = mill_cards(game, cx.controller(), 2);
    if milled.len() >= 2 && shares_all_card_types(game, milled[0], milled[1]) && cx.source_on_battlefield(game) {
        sacrifice(game, cx.source_id());
    }
    Some(())
}
