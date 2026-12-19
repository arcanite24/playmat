//! Endless Evil: "At the beginning of your upkeep, create a token that's a copy of enchanted creature, except the
//! token is 1/1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EndlessEvil.EndlessEvilCloneEffect", apply)];

/// Creates a 1/1 token copy of the creature this Aura is (or last was) attached to.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let o = game.obj(cx.source_id());
    let Some((enchanted, _)) = o.attached_to.or(o.lki_attached_to) else { return Some(()) };
    token_copy_modified(game, d, enchanted, cx.controller(), 1, &|def: &mut CardDef| {
        def.remove_pt_cda();
        def.power = 1;
        def.toughness = 1;
    });
    if d.stopped() {
        return None;
    }
    Some(())
}
