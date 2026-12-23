//! Thought Prison: "Imprint - When Thought Prison enters the battlefield, you may have target player reveal their
//! hand. If you do, choose a nonland card from it and exile that card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ThoughtPrison.ThoughtPrisonImprintEffect", apply)
        .filters(&["StaticFilters.FILTER_CARD_NON_LAND"]),
    Handler::trigger(
        "ThoughtPrison.ThoughtPrisonTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new ThoughtPrisonDamageEffect(), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.PLAYER)",
        shares_color_or_mv,
    ),
    Handler::effect("ThoughtPrison.ThoughtPrisonDamageEffect", deal_two),
];

fn shares_color_or_mv(game: &Game, item: &StackItem) -> bool {
    let Some(spell) = item.cast_spell else { return false };
    let src = item.card;
    let src_zcc = game.obj(src).zcc;
    let Some(&(_, _, imprinted)) = game
        .exiled_for_source
        .iter()
        .rev()
        .find(|&&(s, z, c)| s == src && z == src_zcc && game.obj(c).zone == Zone::Exile)
    else {
        return false;
    };
    let spell_colors = game.colors(spell);
    let imp_colors = game.colors(imprinted);
    if spell_colors.iter().any(|c| imp_colors.contains(c)) {
        return true;
    }
    game.obj(spell).def.mana_value() == game.obj(imprinted).def.mana_value()
}

fn deal_two(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    deal_damage(game, cx.source_id(), Target::Player(p), 2, false);
    Some(())
}

/// Has target player reveal their hand, lets the controller choose a nonland card from it, exiles it, and imprints
/// it on Thought Prison if still on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let (src, zcc) = cx.source;
    let hand = game.player(target_player).hand.clone();
    if !hand.is_empty() {
        let cur_zcc = game.obj(src).zcc;
        let cards = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc: cur_zcc, paren: false, cards });
    }
    let possible: Vec<ObjId> =
        hand.iter().copied().filter(|&c| game.filter_matches(&cx.filters[0], you, Some(src), c)).collect();
    if possible.is_empty() {
        return Some(());
    }
    let Some(&card) = choose_cards(game, d, you, &hand, &possible, 1, 1, "nonland card")?.first() else {
        return Some(());
    };
    let on_bf = cx.source_on_battlefield(game);
    game.move_to(card, Zone::Exile);
    if on_bf && game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
        let name = game.obj(card).name().to_string();
        game.obj_mut(src).add_info("imprint", &format!("[Exiled card - {name}]"));
    }
    Some(())
}
