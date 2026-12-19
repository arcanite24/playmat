//! Iname as One: "When Iname as One dies, you may exile it. If you do, return target Spirit permanent card from your
//! graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InameAsOne.InameAsOneEffect", apply)];

/// Optionally exiles this card from the graveyard; if the controller chooses to do so, returns the target Spirit
/// permanent card from their graveyard to the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let you = cx.controller();
    let src = cx.source_id();
    let msg = format!("Exile {} to return Spirit card?", game.obj(src).name());
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let o = game.obj(src);
    if !o.token && o.zone == Zone::Graveyard && (o.zcc == cx.source.1 || o.zcc == cx.source.1 + 1) {
        game.move_to(src, Zone::Exile);
    }
    if game.obj(target).zone == Zone::Graveyard {
        enter_battlefield(game, d, target, you, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
