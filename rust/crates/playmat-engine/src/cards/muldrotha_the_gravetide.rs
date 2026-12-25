//! Muldrotha, the Gravetide: "During each of your turns, you may play a land and cast a permanent spell of each
//! permanent type from your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "MuldrothaTheGravetide.MuldrothaTheGravetideCastFromGraveyardEffect",
    AsThough::PlayThen(play, mark_used),
)];

const PERM_TYPES: &[CardType] = &[
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Land,
    CardType::Planeswalker,
];

fn type_key(zcc: u32, ct: CardType) -> String {
    format!("muldrotha:{zcc}:{ct:?}")
}

fn available_type(game: &Game, source: ObjId, face: &CardDef) -> Option<CardType> {
    let zcc = game.obj(source).zcc;
    if face.is(CardType::Land) {
        return (game.get_turn_watch(&type_key(zcc, CardType::Land), source) == 0).then_some(CardType::Land);
    }
    PERM_TYPES
        .iter()
        .copied()
        .find(|&ct| ct != CardType::Land && face.is(ct) && game.get_turn_watch(&type_key(zcc, ct), source) == 0)
}

fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.active != Some(seat) || game.obj(cx.source).zone != Zone::Battlefield {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Graveyard || o.owner != seat {
        return None;
    }
    available_type(game, cx.source, face)?;
    Some(PlayWay::default())
}

fn mark_used(game: &mut Game, _d: &mut dyn Decider, source: ObjId, _controller: Seat, card: ObjId) -> Option<()> {
    let def = game.obj(card).def.clone();
    if let Some(ct) = available_type(game, source, &def) {
        let zcc = game.obj(source).zcc;
        game.inc_turn_watch(&type_key(zcc, ct), source, 1);
    }
    Some(())
}
