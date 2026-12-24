//! Evelyn, the Covetous: "Whenever Evelyn, the Covetous or another Vampire you control enters, exile the top card of
//! each player's library with a collection counter on it."

use super::*;

const PLAY_USED_INDEX: usize = usize::MAX;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EvelynTheCovetous.EvelynTheCovetousExileEffect", apply),
    Handler::as_though("EvelynTheCovetous.EvelynTheCovetousCastEffect", AsThough::PlayThen(can_cast, mark_cast)),
    Handler::as_though("EvelynTheCovetous.EvelynTheCovetousManaEffect", AsThough::SpendManaAsAnyColor(spend_any_color)),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut cards = Vec::new();
    for k in 0..game.seats() {
        let p = (controller + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if let Some(top) = game.player(p).library.first().copied() {
            cards.push(top);
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    for &c in &cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some(cx.source);
        }
    }
    for c in cards {
        if game.obj(c).zone == Zone::Exile {
            add_counters_by(game, c, "collection", 1, Some(controller));
        }
    }
    Some(())
}

fn can_cast(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> Option<PlayWay> {
    (seat == cx.controller && !used_this_turn(game, cx) && eligible_card(game, seat, id)).then(PlayWay::default)
}

fn mark_cast(game: &mut Game, _d: &mut dyn Decider, source: ObjId, _controller: Seat, _spell: ObjId) -> Option<()> {
    let entry = (source, game.obj(source).zcc, PLAY_USED_INDEX);
    if !game.watch.did_this_turn.contains(&entry) {
        game.watch.did_this_turn.push(entry);
    }
    Some(())
}

fn spend_any_color(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId) -> bool {
    seat == cx.controller && !used_this_turn(game, cx) && eligible_card(game, seat, id)
}

fn used_this_turn(game: &Game, cx: &StaticCx) -> bool {
    game.watch.did_this_turn.contains(&(cx.source, game.obj(cx.source).zcc, PLAY_USED_INDEX))
}

fn eligible_card(game: &Game, seat: Seat, id: ObjId) -> bool {
    let card = game.obj(id);
    if card.zone != Zone::Exile || card.counter("collection") < 1 {
        return false;
    }
    card.exiled_with.is_some_and(|(exiler, zcc)| game.obj(exiler).zcc == zcc && game.obj(exiler).controller == seat)
}
