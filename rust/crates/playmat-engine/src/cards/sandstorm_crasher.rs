//! Sandstorm Crasher: "Trample. You may exert Sandstorm Crasher as it attacks. When you do, create a tapped and
//! attacking token that's a copy of target creature you control. Sacrifice the token at the beginning of the next
//! end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SandstormCrasher.SandstormCrasherEffect", apply)];

/// Creates a tapped and attacking token copy of the targeted creature you control, with a delayed trigger to
/// sacrifice it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(permanent) = cx.obj(0) else { return Some(()) };
    if game.obj(permanent).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let def = game.obj(permanent).copiable();
    let mut made = Vec::new();
    for _ in 0..token_copies(game, you, &def) {
        let token_def = made_token(game, you, def.clone());
        let id = game.create_obj(token_def, you, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.tapped = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, you, false);
        if d.stopped() {
            return None;
        }
        if let Some((defender, pw)) = choose_attack_defender(game, d, you) {
            sneak_enters(game, id, you, defender, pw);
        } else if d.stopped() {
            return None;
        }
        made.push(id);
    }
    remove_tokens_at_next_end_step(game, &made, cx.source_id(), you, false);
    Some(())
}
