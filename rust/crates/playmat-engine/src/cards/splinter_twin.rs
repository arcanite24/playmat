//! Splinter Twin: "Enchanted creature has '{T}: Create a token that's a copy of this creature, except it has haste.
//! Exile it at the beginning of the next end step.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SplinterTwin.SplinterTwinEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let made = token_copy_with(game, d, src, you, None, true);
    if !made.is_empty() {
        let fixed: Vec<(ObjId, u32)> = made.into_iter().map(|t| (t, game.obj(t).zcc)).collect();
        let delayed = Delayed {
            rule: "At the beginning of the next end step, exile that permanent.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    }
    Some(())
}
