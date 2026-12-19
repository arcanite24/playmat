//! Muse Vessel: "{3}, {T}: Target player exiles a card from their hand. Activate only as a sorcery. {1}: Choose a card
//! exiled with Muse Vessel. You may play that card this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MuseVessel.MuseVesselExileEffect", apply)];

/// Has the target player exile a card from their hand into Muse Vessel's exile zone.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let hand = game.player(player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, player, &hand, &hand, 1, 1, &item_rule(game, cx.item))?;
    let (src, zcc) = cx.source;
    for c in chosen {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    Some(())
}
