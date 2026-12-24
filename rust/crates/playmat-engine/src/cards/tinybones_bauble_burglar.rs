//! Tinybones, Bauble Burglar: "Whenever an opponent discards a card, exile it from their graveyard with a stash
//! counter on it. During your turn, you may play cards you don't own with stash counters on them from exile, and
//! mana of any type can be spent to cast those spells. {3}{B}, {T}: Each opponent discards a card. Activate only as
//! a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TinybonesBaubleBurglar.TinybonesBaubleBurglarTriggeredAbility",
        "new DiscardsACardOpponentTriggeredAbility($0, false)",
        any_batch,
    ),
    Handler::effect("TinybonesBaubleBurglar.TinybonesBaubleBurglarExileEffect", exile_discarded),
    Handler::as_though(
        "TinybonesBaubleBurglar.TinybonesBaubleBurglarPlayEffect",
        AsThough::PlayThen(can_play, mark_stash),
    ),
    Handler::as_though(
        "TinybonesBaubleBurglar.TinybonesBaubleBurglarSpendAnyManaEffect",
        AsThough::SpendManaAsAnyColor(spend_any),
    ),
];

fn exile_discarded(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.item.discarded else {
        return Some(());
    };
    if game.obj(card).zone == Zone::Graveyard {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            add_counters_by(game, card, "stash", 1, Some(cx.controller()));
        }
    }
    Some(())
}

fn can_play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.active != Some(seat) {
        return None;
    }
    let o = game.obj(id);
    (o.zone == Zone::Exile && o.owner != seat && o.counter("stash") > 0).then(PlayWay::default)
}

fn mark_stash(
    game: &mut Game,
    _d: &mut dyn Decider,
    _source: ObjId,
    _controller: Seat,
    spell: ObjId,
) -> Option<()> {
    game.obj_mut(spell).marks.push("tinybones_stash".into());
    Some(())
}

fn spend_any(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId) -> bool {
    if seat != cx.controller {
        return false;
    }
    let o = game.obj(id);
    if o.owner == seat {
        return false;
    }
    match o.zone {
        Zone::Exile => o.counter("stash") > 0,
        Zone::Stack => {
            o.marks.iter().any(|m| m == "tinybones_stash")
                || o.lki_counters.iter().any(|(n, c)| n == "stash" && *c > 0)
        }
        _ => false,
    }
}
