//! Kagha, Shadow Archdruid: "Once during each of your turns, you may play a land or cast a permanent spell from
//! among cards in your graveyard that were put there from your library this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "KaghaShadowArchdruid.KaghaShadowArchdruidEffect",
    AsThough::PlayThen(can_play, mark_used),
)];

fn is_permanent_card(face: &CardDef) -> bool {
    face.types.iter().any(|t| {
        matches!(
            t,
            CardType::Artifact
                | CardType::Battle
                | CardType::Creature
                | CardType::Enchantment
                | CardType::Land
                | CardType::Planeswalker
        )
    })
}

fn can_play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.active != Some(seat) {
        return None;
    }
    if game.obj(cx.source).zone != Zone::Battlefield {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Graveyard || o.owner != seat || !is_permanent_card(face) {
        return None;
    }
    let used = cx.left(game, 0);
    if seat < 31 && (used & (1i32 << seat)) != 0 {
        return None;
    }
    let from_lib = game
        .watch
        .to_graveyard
        .iter()
        .any(|&(gid, gzcc, _)| gid == id && gzcc == o.zcc)
        && game.watch.library_to_graveyard.contains(&seat);
    from_lib.then(PlayWay::default)
}

fn mark_used(game: &mut Game, _d: &mut dyn Decider, source: ObjId, controller: Seat, _spell: ObjId) -> Option<()> {
    if controller < 31 {
        let key = (source, game.static_at(source));
        let bit = 1i32 << controller;
        match game.static_amounts.iter_mut().find(|(o, t, _)| (*o, *t) == key) {
            Some(e) => e.2 |= bit,
            None => game.static_amounts.push((key.0, key.1, bit)),
        }
    }
    Some(())
}
