//! Lux Artillery: "Whenever you cast an artifact creature spell, it gains sunburst. At the beginning of your end step,
//! if there are thirty or more counters among artifacts and creatures you control, Lux Artillery deals 10 damage to
//! each opponent."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "LuxArtillery.LuxArtilleryEffect",
        &[EventType::EntersBattlefield],
        applies,
        replace,
    ),
    Handler::condition("LuxArtillery.LuxArtilleryCondition", thirty_or_more_counters),
];

/// Matches the artifact creature spell the trigger points at (`SetTargetPointer.SPELL`) entering the battlefield.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    matches!(cx.targets.first(), Some((Target::Obj(s), zcc)) if *s == id && game.obj(id).zcc == zcc + 1)
}

/// Gives the entering permanent sunburst counters (+1/+1 if creature, charge otherwise) for each color of mana spent
/// to cast it.
fn replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(id) = ev.target {
        let colors = game.obj(id).spent_colors.iter().filter(|&&k| k > 0).count() as i32;
        if colors > 0 {
            let kind = if game.has_type(id, CardType::Creature) { "+1/+1" } else { "charge" };
            add_entering_counters_by(game, id, kind, colors, Some(ev.player));
        }
    }
    false
}

/// True when there are thirty or more counters among artifacts and creatures you control.
fn thirty_or_more_counters(game: &Game, you: Seat, _source: ObjId) -> bool {
    let total: i32 = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out
                && o.controller == you
                && (game.has_type(id, CardType::Artifact) || game.has_type(id, CardType::Creature))
        })
        .map(|id| game.obj(id).counters.iter().map(|(_, n)| (*n).max(0)).sum::<i32>())
        .sum();
    total >= 30
}
