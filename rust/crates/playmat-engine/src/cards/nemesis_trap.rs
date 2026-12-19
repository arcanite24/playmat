//! Nemesis Trap: "Exile target attacking creature. Create a token that's a copy of that creature. Exile it at the
//! beginning of the next end step."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("NemesisTrap.NemesisTrapEffect", apply)];

/// Exiles the targeted attacking creature, creates a token copy of it (using its pre-exile copiable values), and
/// schedules each created token to be exiled at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(perm) = cx.obj(0) else { return Some(()) };
    let copy_def = game.obj(perm).copiable();
    if game.obj(perm).zone == Zone::Battlefield {
        game.move_to(perm, Zone::Exile);
    }
    for _ in 0..token_copies(game, you, &copy_def) {
        let token_def = made_token(game, you, copy_def.clone());
        let tok = game.create_obj(token_def, you, Zone::Library);
        {
            let o = game.obj_mut(tok);
            o.token = true;
            o.trigger_order = (1 << 32) + tok.0 as u64;
        }
        enter_battlefield(game, d, tok, you, false);
        if d.stopped() {
            return None;
        }
        let zcc = game.obj(tok).zcc;
        let tok_name = game.obj(tok).name().to_string();
        let delayed = Delayed {
            rule: format!("At the beginning of the next end step, Exile {tok_name} at the beginning of the next end step."),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed: vec![(tok, zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem {
            delayed: Some(Arc::new(delayed)),
            ..StackItem::spell(cx.source_id(), you)
        });
    }
    Some(())
}
