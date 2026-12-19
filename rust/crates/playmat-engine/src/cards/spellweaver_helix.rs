//! Spellweaver Helix: "Imprint: When Spellweaver Helix enters the battlefield, you may exile two target sorcery
//! cards from a single graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpellweaverHelix.SpellweaverHelixImprintEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    for card in cx.objs(0) {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.exiled_for_source.push((src, zcc, card));
            game.obj_mut(card).exiled_with = Some((src, zcc));
        }
    }
    Some(())
}
