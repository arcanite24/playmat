//! Bloodlord of Vaasgoth: "Bloodthirst 3. Flying. Whenever you cast a Vampire creature spell, it gains bloodthirst 3."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "BloodlordOfVaasgoth.BloodlordOfVaasgothEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace,
)
.on_start(point)
.lasting()];

/// Captures the targeted Vampire creature spell with its expected zone-change count upon entering the battlefield.
fn point(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some((Target::Obj(spell), _)) = cx.targets.first().copied() else {
        return Some(Vec::new());
    };
    let next_zcc = game.obj(spell).zcc + 1;
    Some(vec![(Target::Obj(spell), next_zcc)])
}

/// Applies once as that spell enters the battlefield, if an opponent of its controller was dealt damage this turn.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    cx.left(game, 1) > 0
        && matches!(cx.targets.first(), Some((Target::Obj(s), zcc)) if *s == id && game.obj(id).zcc == *zcc)
        && game.damaged_players.iter().any(|(_, _, p)| *p != ev.player)
}

/// Puts three +1/+1 counters on the entering creature (bloodthirst 3).
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(id) = ev.target {
        add_counters_by(game, id, "+1/+1", 3, Some(ev.player));
        cx.set_left(game, 0);
    }
    false
}
