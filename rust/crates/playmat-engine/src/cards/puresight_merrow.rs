//! Puresight Merrow: "{W/U}, {Q}: Look at the top card of your library. You may exile that card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PuresightMerrow.PuresightMerrowEffect", apply)];

/// Shows the controller the top card of their library and lets them exile it into this permanent's exile zone.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let zcc = game.obj(src).zcc;
    game.looked_at.push(crate::state::LookedAt { viewer: you, source: src, zcc, bare: false, cards: vec![card] });
    if choose_use(game, d, you, "Exile the card from the top of your library?")? {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.obj_mut(card).exiled_with = Some((src, src_zcc));
            game.exiled_for_source.push((src, src_zcc, card));
        }
    } else if log::kept(game) {
        let line = format!("{} puts the card back on top of their library.", log::player(you));
        log::inform(game, line);
    }
    Some(())
}
