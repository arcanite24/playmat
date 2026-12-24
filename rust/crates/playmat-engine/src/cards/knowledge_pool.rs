//! Knowledge Pool: "Imprint - When Knowledge Pool enters, each player exiles the top three cards of their library.
//! Whenever a player casts a spell from their hand, that player exiles it. If the player does, they may cast another
//! nonland card exiled with Knowledge Pool without paying that card's mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KnowledgePool.KnowledgePoolExileThreeCardsEffect", apply),
    Handler::trigger(
        "KnowledgePool.KnowledgePoolWhenCastFromHandAbility",
        "new SpellCastAllTriggeredAbility(new KnowledgePoolExileAndPlayEffect(), StaticFilters.FILTER_SPELL_A, false)",
        from_hand,
    ),
    Handler::effect("KnowledgePool.KnowledgePoolExileAndPlayEffect", exile_and_play),
];

/// Each living player in turn order exiles the top three cards of their library into Knowledge Pool's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source;
    let seats = game.seats();
    for offset in 0..seats {
        let seat = (controller + offset) % seats;
        if game.player(seat).lost {
            continue;
        }
        let top: Vec<ObjId> = game.player(seat).library.iter().take(3).copied().collect();
        for card in top {
            game.move_to(card, Zone::Exile);
            if game.obj(card).zone == Zone::Exile {
                game.obj_mut(card).exiled_with = Some(src);
                game.exiled_for_source.push((src.0, src.1, card));
            }
        }
    }
    Some(())
}

/// Checks that the spell was cast from hand and is still on the stack (or already resolving).
fn from_hand(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.cast_spell
        .is_some_and(|s| game.obj(s).zone == Zone::Stack && game.obj(s).cast_from == Some(Zone::Hand))
}

/// Exiles the triggering spell into Knowledge Pool's exile zone; if exiled, lets its controller cast another nonland
/// card exiled with Knowledge Pool without paying its mana cost.
fn exile_and_play(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let caster = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .map_or(game.obj(spell).controller, |i| i.controller);
    let src = cx.source;
    Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
    game.move_to(spell, Zone::Exile);
    if game.obj(spell).zone != Zone::Exile {
        return Some(());
    }
    game.obj_mut(spell).exiled_with = Some(src);
    game.exiled_for_source.push((src.0, src.1, spell));

    let msg = format!(
        "Cast another nonland card exiled with {} without paying that card's mana cost?",
        game.obj(src.0).name()
    );
    if !choose_use(game, d, caster, &msg)? {
        return Some(());
    }
    let cands: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| c != spell && game.obj(c).exiled_with == Some(src) && !game.obj(c).def.is(CardType::Land))
        .collect();
    if cands.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, caster, &cands, &cands, 0, 1, "nonland card exiled with Knowledge Pool")?;
    if let Some(&card) = chosen.first() {
        if card != spell && game.obj(card).zone == Zone::Exile {
            cast_free(game, d, caster, card);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
