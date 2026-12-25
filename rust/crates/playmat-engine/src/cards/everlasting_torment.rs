//! Everlasting Torment: "Players can't gain life. Damage can't be prevented. All damage is dealt as though its source
//! had wither."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "EverlastingTorment.DamageDealtAsIfSourceHadWitherEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield || ev.amount <= 0 {
        return false;
    }
    let Some(target) = ev.target else {
        return false;
    };
    game.obj(target).zone == Zone::Battlefield && game.has_type(target, CardType::Creature)
}

fn replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(target) = ev.target else {
        return false;
    };
    let amount = ev.amount;
    if amount <= 0 {
        return false;
    }
    let src_controller = ev.source.map(|s| game.obj(s).controller);
    add_counters_by(game, target, "-1/-1", amount, src_controller);
    ev.amount = 0;
    true
}
