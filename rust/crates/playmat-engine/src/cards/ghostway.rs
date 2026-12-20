//! Ghostway: "Exile each creature you control. Return those cards to the battlefield under their owner's control at
//! the beginning of the next end step."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("Ghostway.GhostwayEffect", apply)];

/// Exiles each creature you control and schedules the exiled cards to return at the beginning of the next end step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let to_exile: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .map(|o| (o, game.obj(o).zcc))
        .collect();
    for &(o, _) in &to_exile {
        game.move_to(o, Zone::Exile);
    }
    let fixed: Vec<(ObjId, u32)> = to_exile
        .into_iter()
        .filter(|(o, old_zcc)| {
            let obj = game.obj(*o);
            !obj.token && obj.zone == Zone::Exile && obj.zcc == old_zcc + 1
        })
        .map(|(o, _)| (o, game.obj(o).zcc))
        .collect();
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
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
