//! Vision, Spectral Synthezoid: "Flying. Once during each of your turns, you may cast a noncreature or Robot spell
//! from your hand without paying its mana cost."

use super::*;
use crate::card::ManaCost;

const USED_KEY: &str = "VisionSpectralSynthezoid.used";

pub const HANDLERS: &[Handler] = &[
    Handler::as_though(
        "VisionSpectralSynthezoid.VisionSpectralSynthezoidEffect",
        AsThough::PlayThen(can_play, mark_used),
    ),
    Handler::condition("VisionSpectralSynthezoid.VisionSpectralSynthezoidCondition", can_use_cond),
];

fn used_this_turn(game: &Game, source: ObjId) -> bool {
    let zcc = game.obj(source).zcc as i32;
    game.watch.card_watch.iter().any(|(k, s, z)| k == USED_KEY && *s == source && *z == zcc)
}

fn can_use_cond(game: &Game, you: Seat, source: ObjId) -> bool {
    game.obj(source).zone == Zone::Battlefield
        && !game.obj(source).phased_out
        && game.active == Some(you)
        && !used_this_turn(game, source)
}

fn can_play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller
        || game.active != Some(seat)
        || game.obj(cx.source).zone != Zone::Battlefield
        || game.obj(cx.source).phased_out
        || used_this_turn(game, cx.source)
    {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Hand || o.owner != seat || face.is(CardType::Land) {
        return None;
    }
    let is_robot = face.subtypes.iter().any(|s| s == "Robot") || game.has_subtype(id, "Robot");
    if face.is(CardType::Creature) && !is_robot {
        return None;
    }
    Some(PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}

fn mark_used(game: &mut Game, _d: &mut dyn Decider, source: ObjId, _controller: Seat, _spell: ObjId) -> Option<()> {
    let zcc = game.obj(source).zcc as i32;
    game.watch.card_watch.push((USED_KEY.to_string(), source, zcc));
    Some(())
}
