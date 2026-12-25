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
    // XMage's ExileSourceEffect uses getSourceCardIfItStillExists (stackMomentSourceZCC == currentZCC), which is
    // always false for DiesSourceTriggeredAbility because Iname's ZCC incremented on moving from battlefield to
    // graveyard, so Iname stays in the graveyard and can even be returned to hand as one of its own targets.
    for c in targets {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
