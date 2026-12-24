//! Swindler's Scheme: "Whenever an opponent casts a spell from their hand, you may reveal the top card of your
//! library. If it shares a card type with that spell, counter that spell and that opponent may cast the revealed card
//! without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "SwindlersScheme.SwindlersSchemeOpponentCastTriggeredAbility",
        "new SpellCastOpponentTriggeredAbility(new SwindlersSchemeEffect(), StaticFilters.FILTER_SPELL_A, true)",
        cast_from_hand,
    ),
    Handler::effect("SwindlersScheme.SwindlersSchemeEffect", apply),
];

fn cast_from_hand(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    t.cast_spell.is_some_and(|s| game.obj(s).cast_from == Some(Zone::Hand))
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    let Some(top) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: vec![(top, Zone::Library)],
    });

    let spell_types = game.obj(spell).def.types.clone();
    let shares_type = game.obj(top).def.types.iter().any(|t| spell_types.contains(t));
    if !shares_type {
        return Some(());
    }

    let opp = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .map_or(game.obj(spell).owner, |i| i.controller);

    if game.obj(spell).zone == Zone::Stack && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), you);
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }

    let top_def = game.obj(top).def.clone();
    if !game.obj(top).is(CardType::Land) && has_targets(game, opp, top, &top_def) {
        let msg = format!("Cast {} without paying its mana cost?", log::object(game, top));
        if choose_use(game, d, opp, &msg)? {
            cast_free(game, d, opp, top);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
