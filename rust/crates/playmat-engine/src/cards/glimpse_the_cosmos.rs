//! Glimpse the Cosmos: "As long as you control a Giant, you may cast Glimpse the Cosmos from your graveyard by paying
//! {U} rather than paying its mana cost. If you cast Glimpse the Cosmos this way and it would be put into your
//! graveyard, exile it instead."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::as_though(
        "GlimpseTheCosmos.GlimpseTheCosmosPlayEffect",
        AsThough::PlayThen(play, mark_exile),
    )
    .in_any_zone(),
    Handler::replacement(
        "GlimpseTheCosmos.GlimpseTheCosmosReplacementEffect",
        &[EventType::ZoneChange],
        never_applies,
        noop,
    )
    .in_any_zone(),
];

fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if id != cx.source || seat != cx.controller || game.obj(id).zone != Zone::Graveyard {
        return None;
    }
    Some(PlayWay { mana: ManaCost::parse("{U}").ok(), costs: Vec::new() })
}

fn mark_exile(game: &mut Game, _d: &mut dyn Decider, _source: ObjId, _controller: Seat, spell: ObjId) -> Option<()> {
    if !game.exile_if_graveyard.contains(&spell) {
        game.exile_if_graveyard.push(spell);
    }
    Some(())
}

fn never_applies(_game: &Game, _cx: &StaticCx, _ev: &Event) -> bool {
    false
}

fn noop(_game: &mut Game, _cx: &StaticCx, _ev: &mut Event) -> bool {
    false
}
