//! Lightning Coils: "At the beginning of your upkeep, if this artifact has five or more charge counters on it, remove
//! all of them from it and create that many 3/1 red Elemental creature tokens with haste. Exile them at the beginning
//! of the next end step."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("LightningCoils.LightningCoilsEffect", apply).tokens(&["ElementalHasteToken"])];

/// Removes all charge counters if there are five or more, creates that many Elemental tokens with haste, and exiles
/// them at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let you = cx.controller();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let counters = game.obj(src).counter("charge");
    if counters < 5 {
        return Some(());
    }
    game.obj_mut(src).counters.retain(|(name, _)| name != "charge");
    let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
    if let Some(token) = cx.tokens.first() {
        cx.create_tokens(game, d, token, counters);
        if d.stopped() {
            return None;
        }
    }
    let made: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !before.contains(id) && game.obj(*id).token && game.obj(*id).zone == Zone::Battlefield)
        .collect();
    remove_tokens_at_next_end_step(game, &made, src, you, true);
    Some(())
}
