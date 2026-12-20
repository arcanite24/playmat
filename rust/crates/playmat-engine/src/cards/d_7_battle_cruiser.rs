//! D-7 Battle Cruiser: "Station 3+ - At the beginning of combat on your turn, create a 2/1 red Klingon Warrior
//! creature token with haste. Sacrifice it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("D7BattleCruiser.D7BattleCruiserEffect", apply).tokens(&["KlingonWarriorToken"])];

/// Creates a 2/1 red Klingon Warrior creature token with haste and schedules a delayed trigger to sacrifice it at
/// the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let before = game.objs.len();
    cx.create_tokens(game, d, &cx.tokens[0], 1);
    if d.stopped() {
        return None;
    }
    let you = cx.controller();
    for i in before..game.objs.len() {
        let id = ObjId(i as u32);
        if game.obj(id).token && game.obj(id).zone == Zone::Battlefield {
            let delayed = crate::state::Delayed {
                rule: "At the beginning of the next end step, sacrifice it.".into(),
                sacrifice: vec![(id, game.obj(id).zcc)],
                warp_exile: Vec::new(),
                effects: Vec::new(),
                source_zcc: cx.source.1,
                fixed: Vec::new(),
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_next_end_step
                .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
        }
    }
    Some(())
}
