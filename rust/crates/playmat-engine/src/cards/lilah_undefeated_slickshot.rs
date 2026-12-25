//! Lilah, Undefeated Slickshot: "Prowess. Whenever you cast a multicolored instant or sorcery spell from your hand,
//! exile that spell instead of putting it into your graveyard as it resolves. If you do, it becomes plotted."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "LilahUndefeatedSlickshot.LilahUndefeatedSlickshotTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new LilahUndefeatedSlickshotEffect(), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false, SetTargetPointer.SPELL)",
        is_multicolored_from_hand,
    ),
    Handler::replacement(
        "LilahUndefeatedSlickshot.LilahUndefeatedSlickshotEffect",
        &[EventType::ZoneChange],
        applies,
        replace,
    ),
];

/// Matches multicolored instant or sorcery spells cast from hand (no intervening-if recheck on resolution).
fn is_multicolored_from_hand(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(spell) = item.cast_spell else { return false };
    let o = game.obj(spell);
    o.zone == Zone::Stack
        && !o.token
        && o.cast_from == Some(Zone::Hand)
        && game.colors(spell).len() >= 2
}

/// Applies once (`Duration.WhileOnStack`) when the tracked spell would move from the stack to a graveyard while
/// resolving (not countered).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if cx.left(game, 1) <= 0 || ev.from != Some(Zone::Stack) || ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some(target) = ev.target else { return false };
    if cx.target_obj(game, 0) != Some(target) {
        return false;
    }
    let o = game.obj(target);
    if o.zone != Zone::Stack || o.token || o.cast_from.is_none() {
        return false;
    }
    let def_types = &o.def.types;
    if !def_types.contains(&CardType::Instant) && !def_types.contains(&CardType::Sorcery) {
        return false;
    }
    game.resolving_item
        .as_ref()
        .is_some_and(|r| r.card == target && r.ability.is_none() && r.delayed.is_none())
}

/// Exiles the resolving spell and makes it plotted (returning true with `ev.to = ev.from` so the outer `move_to`
/// exits immediately instead of moving the card again).
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(spell) = ev.target else { return false };
    cx.set_left(game, 0);
    ev.to = ev.from;
    plot_card(game, spell);
    true
}
