//! Sevinne's Reclamation: "If this spell was cast from a graveyard, you may copy this spell and may choose a new
//! target for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SevinnesReclamation.SevinnesReclamationEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let o = game.obj(src);
    if o.zone != Zone::Stack || o.token || o.cast_from != Some(Zone::Graveyard) {
        return Some(());
    }
    let you = cx.controller();
    if choose_use(game, d, you, "Copy this spell?")? {
        copy_spell_with(game, d, cx.item, you, true, false)?;
    }
    Some(())
}
