//! Luke Skywalker, the Last Jedi: "-6: You get an emblem with 'Prevent all damage that would be dealt to you during
//! combat.' Exile Luke Skywalker, the Last Jedi."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "LukeSkywalkerEmblem.LukeSkywalkerEmblemEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Preventable damage that would be dealt to the emblem's controller during any combat step.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let in_combat = matches!(
        game.step,
        Some(
            Step::BeginCombat
                | Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstCombatDamage
                | Step::CombatDamage
                | Step::EndCombat
        )
    );
    in_combat && ev.kind == EventType::DamagePlayer && ev.player == cx.controller && cx.preventable(ev, false)
}

/// Prevents all of that damage.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, ev.amount);
    false
}
