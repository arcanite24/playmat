//! Alien Symbiosis: "You may cast this card from your graveyard by discarding a card in addition to paying its other
//! costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "AlienSymbiosis.AlienSymbiosisGraveyardEffect",
    AsThough::Play(play),
)
.in_any_zone()];

/// `CAST_FROM_NOT_OWN_HAND_ZONE`: this card, from its controller's graveyard, for {1}{B} with a discard cost.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> Option<PlayWay> {
    (id == cx.source && seat == cx.controller && game.obj(id).zone == Zone::Graveyard).then(|| PlayWay {
        mana: ManaCost::parse("{1}{B}").ok(),
        costs: vec![CostDef::DiscardCardCost {
            filter: crate::card::Filter::default(),
            amount: 1,
            different_names: false,
            random: false,
        }],
    })
}
