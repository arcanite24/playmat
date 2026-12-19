//! Tergrid, God of Fright: "Whenever an opponent sacrifices a nontoken permanent or discards a permanent card, you may
//! put that card from a graveyard onto the battlefield under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TergridGodOfFright.TergridGodOfFrightTriggeredAbility",
        "new OrTriggeredAbility(Zone.BATTLEFIELD, new TergridGodOfFrightEffect(), true, null, new SacrificePermanentTriggeredAbility(Zone.BATTLEFIELD, null, StaticFilters.FILTER_PERMANENT_A, TargetController.OPPONENT, SetTargetPointer.NONE, false), new DiscardsACardOpponentTriggeredAbility(null, false))",
        check,
    ),
    Handler::effect("TergridGodOfFright.TergridGodOfFrightEffect", apply),
];

/// Returns true if the object's card types include at least one permanent type.
fn is_permanent_card(game: &Game, id: ObjId) -> bool {
    game.obj(id).def.types.iter().any(|t| {
        matches!(
            t,
            CardType::Artifact
                | CardType::Battle
                | CardType::Creature
                | CardType::Enchantment
                | CardType::Land
                | CardType::Planeswalker
        )
    })
}

/// Checks that a sacrificed permanent is nontoken and in a graveyard, or a discarded card is a permanent card in a
/// graveyard. Matches Java's `checkTrigger` (no intervening-if recheck on resolution).
fn check(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    if let Some(id) = t.sacrificed_permanent {
        return !game.obj(id).token && game.obj(id).zone == Zone::Graveyard;
    }
    if let Some(id) = t.discarded {
        return is_permanent_card(game, id) && game.obj(id).zone == Zone::Graveyard;
    }
    false
}

/// Puts the sacrificed or discarded card from a graveyard onto the battlefield under your control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.item.sacrificed_permanent.or(cx.item.discarded) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard || game.obj(card).token {
        return Some(());
    }
    put_onto_battlefield(game, d, card, cx.controller());
    if d.stopped() {
        return None;
    }
    Some(())
}
