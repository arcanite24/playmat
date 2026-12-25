//! One with the Multiverse: "You may look at the top card of your library any time. You may play lands and cast spells
//! from the top of your library. Once during each of your turns, you may cast a spell from your hand or the top of
//! your library without paying its mana cost."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("OneWithTheMultiverse.OneWithTheMultiverseCondition", can_cast_free),
    Handler::as_though(
        "OneWithTheMultiverse.OneWithTheMultiverseEffect",
        AsThough::PlayThen(play_free, mark_used),
    ),
];

fn can_cast_free(game: &Game, you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    if o.zone != Zone::Battlefield || game.active != Some(you) {
        return false;
    }
    let key = format!("one_with_multiverse:{}", o.zcc);
    game.get_turn_watch(&key, source) == 0
}

fn play_free(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || !can_cast_free(game, seat, cx.source) {
        return None;
    }
    if face.is(CardType::Land) {
        return None;
    }
    let o = game.obj(id);
    if o.owner != seat {
        return None;
    }
    let from_hand = o.zone == Zone::Hand;
    let from_top = o.zone == Zone::Library && game.player(seat).library.first() == Some(&id);
    if !from_hand && !from_top {
        return None;
    }
    Some(PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}

fn mark_used(game: &mut Game, _d: &mut dyn Decider, source: ObjId, _controller: Seat, _card: ObjId) -> Option<()> {
    let zcc = game.obj(source).zcc;
    let key = format!("one_with_multiverse:{zcc}");
    game.inc_turn_watch(&key, source, 1);
    Some(())
}
