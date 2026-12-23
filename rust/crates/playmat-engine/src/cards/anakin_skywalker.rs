//! Anakin Skywalker // Darth Vader:
//! - "If Anakin Skywalker would die, regenerate and transform him instead." (`AnakinSkywalkerEffect`)
//! - "Whenever Darth Vader attacks, creatures defending player controls get -1/-1 until end of turn for each
//!   +1/+1 counter on Darth Vader." (`UnboostCreaturesDefendingPlayerEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "AnakinSkywalker.AnakinSkywalkerEffect",
        &[EventType::ZoneChange],
        applies_die,
        replace_die,
    ),
    Handler::continuous(
        "AnakinSkywalker.UnboostCreaturesDefendingPlayerEffect",
        affects_defending_creatures,
        Layer::ModifyPt(unboost_pt),
    ),
];

fn applies_die(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target == Some(cx.source) && ev.from == Some(Zone::Battlefield) && ev.to == Some(Zone::Graveyard)
}

fn replace_die(game: &mut Game, cx: &StaticCx, _ev: &mut Event) -> bool {
    let src = cx.source;
    if game.obj(src).zone != Zone::Battlefield || cards::cant_regenerate(game, src) {
        return false;
    }
    let o = game.obj_mut(src);
    o.damage = 0;
    o.deathtouched = false;
    o.tapped = true;
    o.attacking = None;
    o.attacking_pw = None;
    o.blocking.clear();
    transform(game, src);
    true
}

fn affects_defending_creatures(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(defender) = cx.target_player(0) else { return false };
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.controller == defender && game.has_type(id, CardType::Creature)
}

fn unboost_pt(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let n = -game.obj(cx.source).counter("+1/+1");
    (n, n)
}
