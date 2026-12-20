//! Firecat Blitz: "Create X 1/1 red Elemental Cat creature tokens with haste. Exile them at the beginning of the next
//! end step. Flashback {R}{R}, Sacrifice X Mountains."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FirecatBlitz.FirecatBlitzEffect", apply).tokens(&["ElementalCatToken"])];

/// Creates X Elemental Cat tokens and sets up a delayed trigger to exile each one at the beginning of the next end
/// step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let x_value = if !cx.item.sacrificed.is_empty() {
        cx.item.sacrificed.len() as i32
    } else {
        cx.item.x
    };
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let before = game.objs.len();
    if x_value > 0 {
        cx.create_tokens(game, d, token, x_value);
        if d.stopped() {
            return None;
        }
    }
    for i in before..game.objs.len() {
        let id = ObjId(i as u32);
        if game.obj(id).token && game.obj(id).zone == Zone::Battlefield {
            let zcc = game.obj(id).zcc;
            let delayed = Delayed {
                rule: "At the beginning of the next end step, exile that permanent.".into(),
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![EffectDef::ExileTargetEffect],
                source_zcc: cx.source.1,
                fixed: vec![(id, zcc)],
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_next_end_step
                .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, controller) });
        }
    }
    Some(())
}
