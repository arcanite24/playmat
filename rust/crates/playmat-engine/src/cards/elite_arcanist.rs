//! Elite Arcanist: "When Elite Arcanist enters, you may exile an instant card from your hand. {X}, {T}: Copy the exiled
//! card. You may cast the copy without paying its mana cost. X is the mana value of the exiled card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EliteArcanist.EliteArcanistImprintEffect", apply_imprint),
    Handler::effect("EliteArcanist.EliteArcanistCopyEffect", apply_copy),
];

/// Exiles a chosen instant card from the controller's hand and imprints it on Elite Arcanist.
fn apply_imprint(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let hand = game.player(you).hand.clone();
    let eligible: Vec<ObjId> =
        hand.iter().copied().filter(|&c| game.has_type(c, CardType::Instant)).collect();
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
        game.obj_mut(src).add_info("imprint", &format!("[Exiled card - {name}]"));
    }
    Some(())
}

/// Copies the imprinted instant card in exile and optionally casts the copy without paying its mana cost.
fn apply_copy(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let imprinted = game
        .exiled_for_source
        .iter()
        .find_map(|&(s, sz, c)| (s == src && sz == zcc && game.obj(c).zone == Zone::Exile).then_some(c));
    let Some(card) = imprinted else {
        return Some(());
    };
    let def = game.obj(card).def.clone();
    let copy = game.create_obj(def.clone(), you, Zone::Exile);
    Arc::make_mut(&mut game.exile).push(copy);
    game.obj_mut(copy).token = true;
    if choose_use(game, d, you, "Cast the copied card without paying mana cost?")?
        && cast_phase_step_allowed(game, you, copy, &def)
    {
        cast_free_face(game, d, you, copy);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
