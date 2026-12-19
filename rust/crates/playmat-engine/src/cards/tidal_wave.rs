//! Tidal Wave: "Create a 5/5 blue Wall creature token with defender. Sacrifice it at the beginning of the next end
//! step."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TidalWave.TidalWaveEffect", apply).tokens(&["TidalWaveWallToken"])];

/// Creates a 5/5 blue Wall creature token with defender and sets up a delayed trigger to sacrifice it at the
/// beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let before: Vec<ObjId> = game.battlefield.to_vec();
    cx.create_tokens(game, d, &cx.tokens[0], 1);
    if d.stopped() {
        return None;
    }
    let made: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| !before.contains(o) && game.obj(*o).token)
        .map(|o| (o, game.obj(o).zcc))
        .collect();
    if made.is_empty() {
        return Some(());
    }
    let delayed = Delayed {
        rule: "At the beginning of the next end step, that permanent's controller sacrifices it.".into(),
        sacrifice: made,
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: 0,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    let item = StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) };
    game.at_next_end_step.push(item);
    Some(())
}
