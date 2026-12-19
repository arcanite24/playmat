//! Feather, the Redeemed: "Flying. Whenever you cast an instant or sorcery spell that targets a creature you
//! control, exile that card instead of putting it into your graveyard as it resolves. If you do, return it to your
//! hand at the beginning of the next end step."

use super::*;
use crate::card::CardType;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "FeatherTheRedeemed.FeatherTheRedeemedTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new FeatherTheRedeemedEffect(), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false, SetTargetPointer.SPELL)",
        targets_own_creature,
    ),
    Handler::replacement(
        "FeatherTheRedeemed.FeatherTheRedeemedEffect",
        &[EventType::ZoneChange],
        applies,
        replace,
    ),
];

/// Checks whether the cast instant or sorcery spell targets a creature controlled by this ability's controller.
/// Matches Java's `checkTrigger` (no intervening-if recheck on resolution).
fn targets_own_creature(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(spell) = item.cast_spell else { return false };
    if game.obj(spell).zone != Zone::Stack || game.obj(spell).token {
        return false;
    }
    let Some(spell_item) =
        game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
    else {
        return false;
    };
    spell_item.targets.iter().flatten().any(|t| match t {
        Target::Obj(o) => {
            let obj = game.obj(*o);
            obj.zone == Zone::Battlefield
                && obj.controller == item.controller
                && game.has_type(*o, CardType::Creature)
        }
        Target::Player(_) => false,
    })
}

/// Applies once (`Duration.OneUse`) when the tracked cast spell would move from the stack to a graveyard while
/// resolving (not countered by another spell or ability).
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
    game.resolving_item
        .as_ref()
        .is_some_and(|r| r.card == target && r.ability.is_none() && r.delayed.is_none())
}

/// Replaces going to the graveyard with exile and schedules a delayed trigger to return the card to its owner's hand
/// at the beginning of the next end step.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(spell) = ev.target else { return false };
    cx.set_left(game, 0);
    let name = game.obj(spell).name().to_string();
    let expected_zcc = game.obj(spell).zcc + 1;
    let delayed = Delayed {
        rule: format!("return {name} to its owner's hand"),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToHandTargetEffect],
        source_zcc: game.obj(cx.source).zcc,
        fixed: vec![(spell, expected_zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        ..StackItem::spell(cx.source, cx.controller)
    });
    ev.to = Some(Zone::Exile);
    false
}
