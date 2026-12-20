//! Eluge, the Shoreless Sea: "Eluge's power and toughness are each equal to the number of Islands you control.
//! Whenever Eluge enters or attacks, put a flood counter on target land. It's an Island in addition to its other types
//! for as long as it has a flood counter on it. The first instant or sorcery spell you cast each turn costs {U} less to
//! cast for each land you control with a flood counter on it."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("ElugeTheShorelessSea.ElugeTheShorelessSeaPredicate", first_instant_or_sorcery),
    Handler::continuous(
        "ElugeTheShorelessSea.ElugeTheShorelessSeaEffect",
        flooded_land,
        Layer::Type(add_island),
    )
    .and_layers(&[Layer::Ability(add_blue_mana)])
    .lasting(),
    Handler::cost(
        "ElugeTheShorelessSea.SpellsCostReductionControllerEffect",
        CostKind::Reduce,
        eluge_spell_applies,
        eluge_spell_reduce,
    )
    .args(&[
        "filter",
        r#"one_of:new ManaCostsImpl<>("{U}")"#,
        "amount",
        "one_of:true",
    ]),
];

/// Matches an instant or sorcery card while `you` have not cast an instant or sorcery spell yet this turn.
fn first_instant_or_sorcery(game: &Game, you: Seat, _: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    (o.is(CardType::Instant) || o.is(CardType::Sorcery))
        && game.player(you).instants_sorceries_cast == 0
}

/// Applies to the targeted land while it remains that object on the battlefield with at least one flood counter.
fn flooded_land(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).counter("flood") > 0
}

fn add_island(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Island".into()]
}

fn add_blue_mana(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::BlueManaAbility { effects: Vec::new(), cost: Vec::new() }]
}

/// Applies to the first instant or sorcery spell `cx.controller` casts each turn.
fn eluge_spell_applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none()
        && of.seat == cx.controller
        && (of.face.is(CardType::Instant) || of.face.is(CardType::Sorcery))
        && game.player(cx.controller).instants_sorceries_cast == 0
}

/// Reduces the spell's cost by {U} for each land you control with a flood counter on it, reducing generic mana for
/// each {U} not used to reduce blue mana (`reduceGeneric = true`).
fn eluge_spell_reduce(game: &Game, cx: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let mut left = game
        .battlefield
        .iter()
        .filter(|&&o| {
            game.obj(o).controller == cx.controller
                && game.has_type(o, CardType::Land)
                && game.obj(o).counter("flood") > 0
        })
        .count() as u32;
    let blue = left.min(cost.colored[1]);
    cost.colored[1] -= blue;
    cost.phyrexian[1] = cost.phyrexian[1].min(cost.colored[1]);
    left -= blue;
    cost.generic = cost.generic.saturating_sub(left);
}
