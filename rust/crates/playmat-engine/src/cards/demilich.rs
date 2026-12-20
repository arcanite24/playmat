//! Demilich: "This spell costs {U} less to cast for each instant and sorcery spell you've cast this turn.
//! Whenever Demilich attacks, exile up to one target instant or sorcery card from your graveyard. Copy it. You may cast
//! the copy. You may cast Demilich from your graveyard by exiling four instant and/or sorcery cards from your graveyard
//! in addition to paying its other costs."

use super::*;
use crate::card::{Filter, ManaCost, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::cost(
        "Demilich.SpellCostReductionForEachSourceEffect",
        CostKind::Reduce,
        reduces,
        reduce_cost,
    )
    .args(&["one_of:new ManaCostsImpl<>(\"{U}\")", "one_of:InstantAndSorceryCastThisTurn.YOU"])
    .in_any_zone(),
    Handler::as_though("Demilich.DemilichPlayEffect", AsThough::Play(play_from_graveyard)).in_any_zone(),
];

/// Applies to this spell itself when the controller has cast at least one instant or sorcery spell this turn.
fn reduces(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && of.card == cx.source && game.player(cx.controller).instants_sorceries_cast > 0
}

/// Reduces the spell's cost by {U} for each instant and sorcery spell its controller has cast this turn.
fn reduce_cost(game: &Game, cx: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let n = game.player(cx.controller).instants_sorceries_cast;
    let u = Color::U.index();
    cost.colored[u] = cost.colored[u].saturating_sub(n);
}

/// Allows casting this card from its controller's graveyard by paying {U}{U}{U}{U} and exiling four instant and/or
/// sorcery cards from that graveyard in addition to its other costs.
fn play_from_graveyard(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> Option<PlayWay> {
    let o = game.obj(id);
    if id != cx.source || seat != cx.controller || o.zone != Zone::Graveyard {
        return None;
    }
    let filter = Filter::of(vec![Pred::Or {
        xs: vec![Pred::Type { t: CardType::Instant }, Pred::Type { t: CardType::Sorcery }],
    }]);
    let mana = ManaCost::parse("{U}{U}{U}{U}").ok()?;
    Some(PlayWay {
        mana: Some(mana),
        costs: vec![CostDef::ExileFromGraveCost { amount: 4, filter }],
    })
}
