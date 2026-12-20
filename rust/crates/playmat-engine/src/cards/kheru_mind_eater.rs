//! Kheru Mind-Eater: "Menace. Whenever Kheru Mind-Eater deals combat damage to a player, that player exiles a card
//! from their hand face down. You may look at and play cards exiled with Kheru Mind-Eater."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KheruMindEater.KheruMindEaterExileEffect", exile_from_hand),
    Handler::as_though("KheruMindEater.KheruMindEaterEffect", AsThough::Play(play_exiled)),
];

/// Has the player dealt combat damage choose a card from their hand and exile it face down linked to Kheru
/// Mind-Eater.
fn exile_from_hand(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let hand = game.player(player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, player, &hand, &hand, 1, 1, &rule)?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let (src, zcc) = cx.source;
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

/// Allows Kheru Mind-Eater's controller to play cards exiled with it.
fn play_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    let zcc = game.obj(cx.source).zcc;
    let linked = game
        .exiled_for_source
        .iter()
        .any(|(s, z, c)| *s == cx.source && *z == zcc && *c == id);
    linked.then(PlayWay::default)
}
