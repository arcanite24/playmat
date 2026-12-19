//! Jean-Luc, Mon Capitaine: "Flying. Federation -- Faeries you control enter with an additional +1/+1 counter on them
//! for each creature type among non-Borg creatures you already control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "JeanLucMonCapitaine.JeanLucMonCapitaineEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace,
)];

/// A Faerie creature entering under your control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    ev.player == cx.controller && game.has_type(id, CardType::Creature) && game.has_subtype(id, "Faerie")
}

/// Counts distinct creature types among non-Borg creatures you already control (excluding the entering permanent).
fn federation_count_excluding(game: &Game, you: Seat, entering: ObjId) -> i32 {
    let mut types: Vec<String> = Vec::new();
    for &o in game.battlefield.iter() {
        if o == entering {
            continue;
        }
        let ob = game.obj(o);
        if ob.controller != you || !game.has_type(o, CardType::Creature) || game.has_subtype(o, "Borg") {
            continue;
        }
        let mut listed: Vec<String> = ob.creature_types.clone().unwrap_or_else(|| ob.def.subtypes.clone());
        listed.extend(game.added_subtypes(o).into_iter().map(str::to_string));
        for t in listed {
            if !crate::card::NON_CREATURE_TYPES.contains(&t.as_str()) && game.has_subtype(o, &t) && !types.contains(&t) {
                types.push(t);
            }
        }
    }
    types.len() as i32
}

/// Adds +1/+1 counters equal to the Federation count among creatures you already control.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else { return false };
    let num = federation_count_excluding(game, cx.controller, id);
    if num > 0 {
        add_counters_by(game, id, "+1/+1", num, Some(cx.controller));
    }
    false
}
