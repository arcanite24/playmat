//! Uba Mask: "If a player would draw a card, that player exiles that card face up instead. Each player may play
//! cards they exiled with Uba Mask this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "UbaMask.UbaMaskReplacementEffect",
        &[EventType::DrawCard],
        applies_any,
        replace_draw,
    ),
    Handler::as_though("UbaMask.UbaMaskPlayEffect", AsThough::Play(play_uba)),
];

fn uba_mark(src: ObjId, src_zcc: u32, turn: u32) -> String {
    format!("uba_{}_{}_{}", src.0, src_zcc, turn)
}

fn applies_any(_game: &Game, _cx: &StaticCx, _ev: &Event) -> bool {
    true
}

fn replace_draw(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let p = ev.player;
    let Some(card) = game.player(p).library.first().copied() else {
        return false;
    };
    let src_zcc = game.obj(cx.source).zcc;
    let mark = uba_mark(cx.source, src_zcc, game.turn);
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.exiled_with = Some((cx.source, src_zcc));
        o.marks.push(mark);
    }
    true
}

fn play_uba(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    let o = game.obj(id);
    if o.zone != Zone::Exile || o.owner != seat {
        return None;
    }
    let src_zcc = game.obj(cx.source).zcc;
    let mark = uba_mark(cx.source, src_zcc, game.turn);
    o.marks.contains(&mark).then(PlayWay::default)
}
