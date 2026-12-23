//! Maralen, Fae Ascendant: "Whenever Maralen or another Elf or Faerie you control enters, exile the top two cards
//! of target opponent's library."

use super::*;

const EXILED_KEY: &str = "Maralen.exiled";
const USED_KEY: &str = "Maralen.used";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MaralenFaeAscendant.MaralenFaeAscendantEffect", apply),
    Handler::as_though(
        "MaralenFaeAscendant.MaralenFaeAscendantCastFromExileEffect",
        AsThough::PlayThen(may_cast_free, mark_used),
    ),
];

/// Exiles the top two cards of target opponent's library into this permanent's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let top: Vec<ObjId> = game.player(opp).library.iter().copied().take(2).collect();
    if top.is_empty() {
        return Some(());
    }
    let (src, zcc) = cx.source;
    for card in top {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.obj_mut(card).exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, card));
            game.watch.card_watch.push((EXILED_KEY.to_string(), card, src.0 as i32));
        }
    }
    Some(())
}

fn may_cast_free(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile || face.is(CardType::Land) {
        return None;
    }
    if game.obj(cx.source).zone != Zone::Battlefield {
        return None;
    }
    let used = game.watch.card_watch.iter().any(|(k, s, _)| k == USED_KEY && *s == cx.source);
    if used {
        return None;
    }
    let exiled_here = game
        .watch
        .card_watch
        .iter()
        .any(|(k, c, s)| k == EXILED_KEY && *c == id && *s == cx.source.0 as i32);
    if !exiled_here {
        return None;
    }
    let max_mv = game
        .battlefield
        .iter()
        .filter(|&&p| {
            game.obj(p).controller == cx.controller
                && (game.has_subtype(p, "Elf") || game.has_subtype(p, "Faerie"))
        })
        .count();
    (face.mana_value() <= max_mv as u32).then(|| PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}

fn mark_used(game: &mut Game, _d: &mut dyn Decider, source: ObjId, _controller: Seat, _spell: ObjId) -> Option<()> {
    game.watch.card_watch.push((USED_KEY.to_string(), source, 1));
    Some(())
}
