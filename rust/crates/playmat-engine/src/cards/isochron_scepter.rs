//! Isochron Scepter: "Imprint: When Isochron Scepter enters the battlefield, you may exile an instant card with mana
//! value 2 or less from your hand. {2}, {T}: You may copy the exiled card. If you do, you may cast the copy without
//! paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("IsochronScepter.IsochronScepterImprintEffect", imprint),
    Handler::effect("IsochronScepter.IsochronScepterCopyEffect", copy_and_cast),
];

/// Exiles a chosen instant card with mana value 2 or less from the controller's hand and imprints it on Isochron
/// Scepter.
fn imprint(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let hand = game.player(you).hand.clone();
    let eligible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Instant) && game.obj(c).def.mana_value() <= 2)
        .collect();
    if hand.is_empty() || eligible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &eligible, 1, 1, &item_rule(game, cx.item))?.first().copied();
    let Some(card) = chosen else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile && cx.source_on_battlefield(game) {
        game.obj_mut(card).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
        let name = game.obj(card).name().to_string();
        game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
    }
    Some(())
}

/// Optionally copies the first imprinted card still in exile, then optionally casts the copy without paying its mana
/// cost.
fn copy_and_cast(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let Some(&(_, _, imprinted)) =
        game.exiled_for_source.iter().find(|&&(s, z, c)| s == src && z == zcc && game.obj(c).zone == Zone::Exile)
    else {
        return Some(());
    };
    let name = game.obj(imprinted).name().to_string();
    if !choose_use(game, d, you, &format!("Create a copy of {name}?"))? {
        return Some(());
    }
    let def = game.obj(imprinted).def.clone();
    let copy = game.create_obj(def, you, Zone::Exile);
    Arc::make_mut(&mut game.exile).push(copy);
    game.obj_mut(copy).token = true;
    if choose_use(game, d, you, "Cast the copied card without paying mana cost?")? {
        cast_free(game, d, you, copy);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
