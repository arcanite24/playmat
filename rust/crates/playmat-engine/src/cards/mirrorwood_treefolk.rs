//! Mirrorwood Treefolk: "{2}{R}{W}: The next time damage would be dealt to Mirrorwood Treefolk this turn, that
//! damage is dealt to any target instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "MirrorwoodTreefolk.MirrorwoodTreefolkEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

/// Next damage event to Mirrorwood Treefolk while the effect is unused and the chosen target is still valid.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePermanent
        && ev.target == Some(cx.source)
        && cx.left(game, 1) > 0
        && (cx.target_obj(game, 0).is_some_and(|o| game.obj(o).zone == Zone::Battlefield)
            || cx.target_player(0).is_some())
}

/// Redirect that damage to the chosen permanent or player and consume the one-shot replacement.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(obj) = cx.target_obj(game, 0).filter(|o| game.obj(*o).zone == Zone::Battlefield) {
        cx.set_left(game, 0);
        redirect_damage(game, ev, obj);
        return true;
    }
    if let Some(player) = cx.target_player(0) {
        let Some(source) = ev.source else { return false };
        cx.set_left(game, 0);
        game.damage_applied = Some(ev.applied.clone());
        let life = deal_damage(game, source, Target::Player(player), ev.amount, ev.combat);
        if ev.combat && life > 0 {
            game.redirected_life.push(life);
        }
        return true;
    }
    false
}
