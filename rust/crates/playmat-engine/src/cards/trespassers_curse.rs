//! Trespasser's Curse: "Enchant player. Whenever a creature enters under enchanted player's control, that player
//! loses 1 life and you gain 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TrespassersCurse.TrespassersCurseTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(new TrespassersCurseEffect(), StaticFilters.FILTER_PERMANENT_CREATURE)",
        entered_under_enchanted,
    ),
    Handler::effect("TrespassersCurse.TrespassersCurseEffect", lose_and_gain_life),
];

/// Triggers when a creature enters the battlefield under the enchanted player's control.
/// No intervening-if clause, so resolution always proceeds once on the stack.
fn entered_under_enchanted(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let s = game.obj(item.card);
    if s.zone != Zone::Battlefield || item.ability.is_some_and(|(_, z)| s.zcc != z) {
        return false;
    }
    let Some(enchanted) = s.attached_to_player else { return false };
    let Some(entering) = item.entering else { return false };
    game.obj(entering).controller == enchanted && game.has_type(entering, CardType::Creature)
}

/// Enchanted player loses 1 life and this Aura's controller gains 1 life.
fn lose_and_gain_life(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let enchanted = if cx.source_on_battlefield(game) {
        src.attached_to_player
    } else {
        src.lki_attached_to_player
    };
    let Some(enchanted) = enchanted else { return Some(()) };
    lose_life_by(game, enchanted, 1, Some(cx.source_id()), false);
    gain_life(game, cx.controller(), 1);
    Some(())
}
