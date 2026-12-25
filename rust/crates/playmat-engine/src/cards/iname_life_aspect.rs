//! Iname, Life Aspect: "When Iname, Life Aspect dies, you may exile it. If you do, return any number of target Spirit
//! cards from your graveyard to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InameLifeAspect.InameLifeAspectEffect", apply)];

/// Optionally exiles this card from the graveyard; if the controller chooses to do so, returns the target Spirit cards
/// from their graveyard to their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let targets = cx.objs(0);
    let you = cx.controller();
    let src = cx.source_id();
    let msg = format!("Exile {} to return Spirit cards?", game.obj(src).name());
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let o = game.obj(src);
    // XMage's `ExileSourceEffect` uses `getSourceCardIfItStillExists` (`stackMomentSourceZCC == currentZCC`), so it
    // does not exile Iname after its ZCC incremented from battlefield to graveyard.
    if !o.token && o.zone == Zone::Graveyard && o.zcc == cx.source.1 {
        game.move_to(src, Zone::Exile);
    }
    for c in targets {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
