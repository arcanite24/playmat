//! Darigaaz Reincarnated: "If Darigaaz Reincarnated would die, instead exile it with three egg counters on it.
//! At the beginning of your upkeep, if Darigaaz is exiled with an egg counter on it, remove an egg counter from it.
//! Then if Darigaaz has no egg counters on it, return it to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "DarigaazReincarnated.DarigaazReincarnatedDiesEffect",
        &[EventType::ZoneChange],
        dies_applies,
        dies_replace,
    ),
    Handler::effect("DarigaazReincarnated.DarigaazReincarnatedReturnEffect", upkeep_return),
    Handler::condition("DarigaazReincarnated.DarigaazReincarnatedCondition", has_egg_counter),
];

fn dies_applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target == Some(cx.source) && ev.from == Some(Zone::Battlefield) && ev.to == Some(Zone::Graveyard)
}

fn dies_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let src = cx.source;
    game.move_to(src, Zone::Exile);
    if game.obj(src).zone == Zone::Exile {
        add_counters_by(game, src, "egg", 3, Some(cx.controller));
    }
    ev.to = Some(Zone::Exile);
    true
}

fn has_egg_counter(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    o.zone == Zone::Exile && o.counter("egg") > 0
}

fn upkeep_return(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Exile {
        return Some(());
    }
    let count = game.obj(src).counter("egg");
    if count > 0 {
        let ob = game.obj_mut(src);
        for c in ob.counters.iter_mut() {
            if c.0 == "egg" {
                c.1 -= 1;
                break;
            }
        }
        ob.counters.retain(|(_, k)| *k > 0);
    }
    if game.obj(src).counter("egg") == 0
        && !put_cards(game, d, cx.controller(), &[src], crate::card::PutCards::Battlefield)
    {
        return None;
    }
    Some(())
}
