//! Thelon of Havenwood: "Each Fungus creature gets +1/+1 for each spore counter on it. {B}{G}, Exile a Fungus card
//! from a graveyard: Put a spore counter on each Fungus on the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "ThelonOfHavenwood.ThelonOfHavenwoodBoostEffect",
        is_fungus_creature,
        Layer::ModifyPt(spore_boost),
    ),
    Handler::pay_cost("ThelonOfHavenwood.ExileFromGraveCost", can_pay, pay)
        .filters(&["filterCard"]),
];

fn is_fungus_creature(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
        && game.has_subtype(id, "Fungus")
}

fn spore_boost(game: &Game, _cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let n = game.obj(id).counter("spore");
    (n, n)
}

fn matching_in_graveyards(game: &Game, cx: &PayCostCx) -> Vec<ObjId> {
    let Some(filter) = cx.filters.first() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for p in 0..game.seats() {
        for &c in &game.player(p).graveyard {
            if game.filter_matches(filter, cx.seat, Some(cx.source), c) {
                out.push(c);
            }
        }
    }
    out
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !matching_in_graveyards(game, cx).is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let choices = matching_in_graveyards(game, cx);
    if choices.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards(game, d, cx.seat, &choices, &choices, 1, 1, "Fungus card from a graveyard")?;
    let Some(&card) = chosen.first() else {
        return Some(false);
    };
    game.move_to(card, Zone::Exile);
    Some(true)
}
