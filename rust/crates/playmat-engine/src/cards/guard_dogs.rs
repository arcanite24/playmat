//! Guard Dogs: "{2}{W}, {T}: Choose a permanent you control. Prevent all combat damage target creature would deal
//! this turn if it shares a color with that permanent."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "GuardDogs.GuardDogsEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(start)];

/// Keeps the targeted creature at index 0 and chooses a permanent you control (not targeted) at index 1.
fn start(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out: Vec<(Target, u32)> = cx.targets.iter().take(1).copied().collect();
    let can: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.obj(*o).controller == cx.controller)
        .collect();
    if can.is_empty() {
        return Some(out);
    }
    loop {
        match ask(game, d, cx.controller, &Query::Cards { objs: can.clone(), required: true }) {
            Answer::Obj(o) if can.contains(&o) => {
                out.push((Target::Obj(o), game.obj(o).zcc));
                return Some(out);
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
}

/// Colors of a permanent, or its last known colors if it moved to a graveyard or exile.
fn permanent_or_lki_colors(game: &Game, id: ObjId, expected_zcc: u32) -> Option<Vec<Color>> {
    let o = game.obj(id);
    if o.zone == Zone::Battlefield && o.zcc == expected_zcc {
        Some(game.colors(id))
    } else if matches!(o.zone, Zone::Graveyard | Zone::Exile) && o.zcc == expected_zcc + 1 {
        let def = o.lki_def.as_ref().unwrap_or(&o.def);
        let mut cols = def.colors.clone();
        for c in def.cost.colors() {
            if !cols.contains(&c) {
                cols.push(c);
            }
        }
        Some(cols)
    } else {
        None
    }
}

/// Preventable combat damage from the targeted creature if it shares a color with the chosen permanent.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, true) {
        return false;
    }
    let (Some((Target::Obj(target_id), target_zcc)), Some((Target::Obj(chosen_id), chosen_zcc))) =
        (cx.targets.first(), cx.targets.get(1))
    else {
        return false;
    };
    if ev.source != Some(*target_id) {
        return false;
    }
    let Some(target_colors) = permanent_or_lki_colors(game, *target_id, *target_zcc) else {
        return false;
    };
    let Some(chosen_colors) = permanent_or_lki_colors(game, *chosen_id, *chosen_zcc) else {
        return false;
    };
    target_colors.iter().any(|c| chosen_colors.contains(c))
}

/// Prevents all of that combat damage.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
