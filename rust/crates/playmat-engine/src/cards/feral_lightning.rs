//! Feral Lightning: "Create three 3/1 red Elemental creature tokens with haste. Exile them at the beginning of the
//! next end step."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FeralLightning.FeralLightningEffect", apply).tokens(&["ElementalHasteToken"])];

/// Creates three 3/1 red Elemental creature tokens with haste and schedules a delayed trigger to exile them at the
/// beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(tok) = cx.tokens.first() else { return Some(()) };
    let controller = cx.controller();
    let src = cx.source_id();
    let def = Arc::new(tok.card());
    token_image(game, tok, src);
    let mut created = Vec::new();
    for _ in 0..3 {
        for _ in 0..token_copies(game, controller, &def) {
            let token_def = made_token(game, controller, def.clone());
            let id = game.create_obj(token_def, controller, Zone::Library);
            let o = game.obj_mut(id);
            o.token = true;
            o.trigger_order = (1 << 32) + id.0 as u64;
            enter_battlefield(game, d, id, controller, false);
            created.push((id, game.obj(id).zcc));
        }
    }
    if !created.is_empty() {
        let delayed = Delayed {
            rule: "At the beginning of the next end step, exile those tokens.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed: created,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, controller) });
    }
    Some(())
}
