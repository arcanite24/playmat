//! Cabaretti Confluence: first mode, "Create a token that's a copy of target creature you control. It gains haste.
//! Sacrifice it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CabarettiConfluence.CabarettiConfluenceEffect", apply)];

/// Creates a token copy of the targeted creature with haste and schedules it to be sacrificed at the beginning of the
/// next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = cx.controller();
    let made = token_copy_with(game, d, target, controller, None, true);
    if d.stopped() {
        return None;
    }
    let sacrifice: Vec<(ObjId, u32)> = made
        .into_iter()
        .filter(|&id| game.obj(id).zone == Zone::Battlefield)
        .map(|id| (id, game.obj(id).zcc))
        .collect();
    if !sacrifice.is_empty() {
        let delayed = Delayed {
            rule: "At the beginning of the next end step, sacrifice the token copies.".into(),
            sacrifice,
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: 0,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), controller) });
    }
    Some(())
}
