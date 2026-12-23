//! Spellweaver Helix:
//! - "Imprint: When Spellweaver Helix enters the battlefield, you may exile two target sorcery cards from a single
//!   graveyard."
//! - "Whenever a player casts a card, if it has the same name as one of the cards exiled with Spellweaver Helix, you
//!   may copy the other. If you do, you may cast the copy without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SpellweaverHelix.SpellweaverHelixImprintEffect", apply),
    Handler::trigger(
        "SpellweaverHelix.SpellweaverHelixTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new SpellweaverHelixCastEffect(), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.SPELL)",
        matches_imprinted,
    ),
    Handler::effect("SpellweaverHelix.SpellweaverHelixCastEffect", cast_other),
];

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

fn imprinted_cards(game: &Game, src: ObjId, zcc: u32) -> Vec<ObjId> {
    game.exiled_for_source
        .iter()
        .filter(|&&(s, z, c)| s == src && z == zcc && game.obj(c).zone == Zone::Exile)
        .map(|&(_, _, c)| c)
        .collect()
}

fn matches_imprinted(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(spell)) = item.targets.first().and_then(|g| g.first()) else {
        return false;
    };
    if game.obj(*spell).token {
        return false;
    }
    let spell_name = game.obj(*spell).name();
    let zcc = game.obj(item.card).zcc;
    imprinted_cards(game, item.card, zcc).iter().any(|&c| game.obj(c).name() == spell_name)
}

fn cast_other(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let spell_name = game.obj(spell).name().to_string();
    let imprinted = imprinted_cards(game, src, zcc);
    let Some(matched_pos) = imprinted.iter().position(|&c| game.obj(c).name() == spell_name) else {
        return Some(());
    };
    let other_opt = imprinted
        .iter()
        .enumerate()
        .find(|&(i, _)| i != matched_pos)
        .map(|(_, &c)| c);
    let Some(other) = other_opt else {
        return Some(());
    };
    let other_name = game.obj(other).name().to_string();
    if !choose_use(game, d, you, &format!("Create a copy of {other_name}?"))? {
        return Some(());
    }
    let def = game.obj(other).def.clone();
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
