//! Sudden Disappearance: "Exile all nonland permanents target player controls. Return the exiled cards to the
//! battlefield under their owner's control at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SuddenDisappearance.SuddenDisappearanceEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(_p) = cx.player(0) else { return Some(()) };
    // XMage's `SuddenDisappearanceEffect` passes `StaticFilters.FILTER_PERMANENTS_NON_LAND` (no controller
    // predicate) to `getActivePermanents`, exiling all phased-in nonland permanents on the battlefield.
    let gone: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && !game.has_type(id, CardType::Land))
        .collect();
    if gone.is_empty() {
        return Some(());
    }
    for &o in &gone {
        if game.obj(o).zone == Zone::Battlefield {
            game.move_to(o, Zone::Exile);
        }
    }
    let fixed: Vec<(ObjId, u32)> = gone
        .iter()
        .copied()
        .filter(|&o| game.obj(o).zone == Zone::Exile && !game.obj(o).token)
        .map(|o| (o, game.obj(o).zcc))
        .collect();
    if fixed.is_empty() {
        return Some(());
    }
    let delayed = Delayed {
        rule: "At the beginning of the next end step, return that card to the battlefield under its owner's control."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToBattlefieldTargetEffect {
            your_control: false,
            tapped: false,
            counters: None,
        }],
        source_zcc: cx.source.1,
        fixed,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}
