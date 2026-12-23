//! Nivmagus Elemental: "Exile an instant or sorcery spell you control: Put two +1/+1 counters on Nivmagus Elemental."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("NivmagusElemental.NivmagusElementalCost", can_pay, pay)];

fn eligible_spells(game: &Game, seat: Seat) -> Vec<ObjId> {
    game.stack
        .iter()
        .filter(|i| {
            i.ability.is_none()
                && i.delayed.is_none()
                && i.controller == seat
                && (game.has_type(i.card, CardType::Instant) || game.has_type(i.card, CardType::Sorcery))
        })
        .map(|i| i.card)
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !eligible_spells(game, cx.seat).is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let spells = eligible_spells(game, cx.seat);
    if spells.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards(game, d, cx.seat, &spells, &spells, 1, 1, "exile")?;
    let Some(&spell) = chosen.first() else {
        return Some(false);
    };
    let Some(pos) = game
        .stack
        .iter()
        .position(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none() && i.controller == cx.seat)
    else {
        return Some(false);
    };
    Arc::make_mut(&mut game.stack).remove(pos);
    if !game.obj(spell).token {
        game.move_to(spell, Zone::Exile);
    }
    Some(true)
}
