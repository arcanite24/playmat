//! Curse of Silence:
//! - "As Curse of Silence enters, choose a card name."
//! - "Spells with the chosen name enchanted player casts cost {2} more to cast."
//! - "Whenever enchanted player casts a spell with the chosen name, you may sacrifice Curse of Silence. If you do,
//!   draw a card."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::cost("CurseOfSilence.CurseOfSilenceCostEffect", CostKind::Increase, cost_applies, increase_two),
    Handler::trigger(
        "CurseOfSilence.CurseOfSilenceTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new DoIfCostPaid(new DrawCardSourceControllerEffect(1), new SacrificeSourceCost()), StaticFilters.FILTER_SPELL_A, false)",
        cast_matches,
    ),
];

/// Returns the non-empty card name chosen for `source` by `ChooseACardNameEffect`.
fn chosen_name(game: &Game, source: ObjId) -> Option<&str> {
    game.obj(source).chosen_name.as_deref().filter(|n| !n.is_empty())
}

/// Checks whether `of` is a spell cast by the enchanted player with the chosen card name.
fn cost_applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_some() {
        return false;
    }
    let src = game.obj(cx.source);
    if src.zone != Zone::Battlefield || src.attached_to_player != Some(of.seat) {
        return false;
    }
    let Some(name) = chosen_name(game, cx.source) else {
        return false;
    };
    game.obj(of.card).name() == name || of.face.name == name
}

/// Increases the spell's generic mana cost by `{2}` (`CardUtil.increaseCost(abilityToModify, 2)`).
fn increase_two(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_add(2);
}

/// Checks `CurseOfSilenceTriggeredAbility.checkTrigger` when the spell is cast; returns true on resolution so the
/// trigger is not re-checked after the aura may have left the battlefield.
fn cast_matches(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let src = game.obj(item.card);
    if src.zone != Zone::Battlefield {
        return false;
    }
    let Some(enchanted) = src.attached_to_player else {
        return false;
    };
    let Some(spell) = item.cast_spell else {
        return false;
    };
    if game.obj(spell).controller != enchanted {
        return false;
    }
    let Some(name) = chosen_name(game, item.card) else {
        return false;
    };
    game.obj(spell).name() == name
}
