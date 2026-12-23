//! Treacherous Link: "Enchant creature. All damage that would be dealt to enchanted creature is dealt to its
//! controller instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "TreacherousLink.TreacherousLinkEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePermanent
        && ev.amount > 0
        && game.attached(cx.source).is_some_and(|a| ev.target == Some(a))
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(source) = ev.source else { return false };
    let Some(target) = ev.target else { return false };
    let ctrl = game.obj(target).controller;
    if log::kept(game) {
        let line = format!(
            "{}: {} damage redirected from {} to {}",
            game.obj(cx.source).name(),
            ev.amount,
            game.obj(target).name(),
            log::player(ctrl)
        );
        log::inform(game, line);
    }
    game.damage_applied = Some(ev.applied.clone());
    let life = deal_damage(game, source, Target::Player(ctrl), ev.amount, ev.combat);
    if ev.combat && life > 0 {
        game.redirected_life.push(life);
    }
    true
}
