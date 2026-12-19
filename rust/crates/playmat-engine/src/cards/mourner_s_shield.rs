//! Mourner's Shield: "Imprint - When Mourner's Shield enters the battlefield, you may exile target card from a
//! graveyard. {2}, {T}: Prevent all damage that would be dealt this turn by a source of your choice that shares a
//! color with the exiled card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MournersShield.MournersShieldImprintEffect", imprint)];

/// Exiles the target card from a graveyard into this permanent's exile zone and imprints it.
fn imprint(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
        if cx.source_on_battlefield(game) {
            let name = game.obj(card).name().to_string();
            game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
        }
    }
    Some(())
}
