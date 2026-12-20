//! Hate Mirage: "Choose up to two target creatures you don't control. For each of those creatures, create a token
//! that's a copy of that creature. Those tokens gain haste. Exile them at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HateMirage.HateMirageEffect", apply)];

/// For each targeted creature, creates a token copy with haste and schedules it to be exiled at the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let source = cx.source_id();
    for target in cx.objs(0) {
        let made = token_copy_with(game, d, target, controller, None, true);
        let them: Vec<(ObjId, u32)> = made.iter().map(|t| (*t, game.obj(*t).zcc)).collect();
        if them.is_empty() {
            continue;
        }
        let rule = "At the beginning of the next end step, exile the token copies.".into();
        let delayed = Delayed {
            rule,
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed: them,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(source, controller) });
    }
    Some(())
}
