//! Prototype Portal: "Imprint - When Prototype Portal enters, you may exile an artifact card from your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PrototypePortal.PrototypePortalEffect", apply),
    Handler::effect("PrototypePortal.PrototypePortalCreateTokenEffect", create_copy),
];

/// Exiles a chosen artifact card from the controller's hand and imprints it on Prototype Portal.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let artifacts: Vec<ObjId> = hand.iter().copied().filter(|&c| game.has_type(c, CardType::Artifact)).collect();
    if artifacts.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &artifacts, 1, 1, "exile an artifact card")?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let src = cx.source_id();
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile && cx.source_on_battlefield(game) {
        let zcc = game.obj(src).zcc;
        game.obj_mut(card).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
        let name = game.obj(card).name().to_string();
        game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
    }
    Some(())
}

/// Creates a token that's a copy of the card imprinted with Prototype Portal.
fn create_copy(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let Some(card) = game
        .exiled_for_source
        .iter()
        .find(|&&(s, z, c)| s == src && z == zcc && game.obj(c).zone == Zone::Exile)
        .map(|&(_, _, c)| c)
    else {
        return Some(());
    };
    token_copy(game, d, card, cx.controller(), None);
    if d.stopped() { None } else { Some(()) }
}
