//! Kayla's Music Box: "{W}, {T}: Look at the top card of your library, then exile it face down. {T}: Until end of
//! turn, you may play cards you own exiled with Kayla's Music Box."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KaylasMusicBox.KaylasMusicBoxExileEffect", exile_top),
    Handler::as_though("KaylasMusicBox.KaylasMusicBoxPlayFromExileEffect", AsThough::Play(play_from_exile)),
];

/// Looks at the top card of the controller's library and exiles it face down linked to Kayla's Music Box.
fn exile_top(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    game.looked_at.push(crate::state::LookedAt {
        viewer: you,
        source: src,
        zcc,
        bare: true,
        cards: vec![card],
    });
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.face_down = true;
        o.exiled_face_down = true;
        o.exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
    }
    Some(())
}

/// Allows playing cards the controller owns that were exiled with Kayla's Music Box.
fn play_from_exile(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Exile || o.owner != seat {
        return None;
    }
    let zcc = game.obj(cx.source).zcc;
    let linked = game
        .exiled_for_source
        .iter()
        .any(|(s, z, c)| *s == cx.source && *z == zcc && *c == id);
    linked.then(PlayWay::default)
}
