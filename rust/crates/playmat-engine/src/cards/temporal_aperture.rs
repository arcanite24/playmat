//! Temporal Aperture: "{5}, {T}: Shuffle your library, then reveal the top card. Until end of turn, for as long as
//! that card remains on top of your library, play with the top card of your library revealed and you may play that
//! card without paying its mana cost."

use super::*;
use crate::card::ManaCost;
use crate::state::ResolvedStatic;

const CAST_HANDLER: &str = "TemporalAperture.TemporalApertureTopCardCastEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TemporalAperture.TemporalApertureEffect", apply),
    Handler::as_though("TemporalAperture.TemporalApertureTopCardCastEffect", AsThough::Play(can_play_top)),
];

/// Shuffles the controller's library, reveals the top card, and registers an end-of-turn `AsThough::Play` static
/// allowing that card to be played without paying its mana cost while it remains on top of the library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    let Some(top) = game.player(you).library.first().copied() else { return Some(()) };
    let zcc = game.obj(top).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: vec![(top, Zone::Library)],
    });
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CAST_HANDLER})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp,
        targets: vec![(Target::Obj(top), zcc)],
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

/// Allows the controller to play the tracked card without paying its mana cost while it remains on top of their
/// library.
fn can_play_top(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Library || game.player(seat).library.first().copied() != Some(id) {
        return None;
    }
    if !cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc) {
        return None;
    }
    Some(PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}
