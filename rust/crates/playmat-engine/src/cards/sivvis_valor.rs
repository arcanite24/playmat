//! Sivvi's Valor: "If you control a Plains, you may tap an untapped creature you control rather than pay Sivvi's
//! Valor's mana cost. All damage that would be dealt to target creature this turn is dealt to you instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SivvisValor.SivvisValorEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePermanent
        && ev.amount > 0
        && cx.target_obj(game, 0).is_some_and(|o| game.obj(o).zone == Zone::Battlefield && ev.target == Some(o))
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(source) = ev.source else { return false };
    let Some(target) = cx.target_obj(game, 0).filter(|o| game.obj(*o).zone == Zone::Battlefield) else {
        return false;
    };
    if log::kept(game) {
        let line = format!(
            "{}: {} damage redirected from {} to {}",
            game.obj(cx.source).name(),
            ev.amount,
            game.obj(target).name(),
            log::player(cx.controller)
        );
        log::inform(game, line);
    }
    game.damage_applied = Some(ev.applied.clone());
    let life = deal_damage(game, source, Target::Player(cx.controller), ev.amount, ev.combat);
    if ev.combat && life > 0 {
        game.redirected_life.push(life);
    }
    true
}
