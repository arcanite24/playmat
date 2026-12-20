//! Boreal Outrider: "Whenever you cast a creature spell, if {S} of any of that spell's colors was spent to cast it,
//! that creature enters with an additional +1/+1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("BorealOutrider.BorealOutriderCondition", snow_color_spent),
    Handler::replacement("BorealOutrider.BorealOutriderEffect", &[EventType::EntersBattlefield], applies, replace)
        .on_start(the_spell),
];

/// `ManaPaidSourceWatcher.checkSnowColor`: snow mana of at least one of the cast spell's colors was spent on it.
fn snow_color_spent(game: &Game, _: Seat, source: ObjId) -> bool {
    let Some(item) = super::liberator_urzas_battlethopter::trigger_item(game, source) else { return true };
    let Some(spell) = item.cast_spell else { return false };
    let snow = game.obj(spell).snow_spent_colors;
    game.colors(spell).iter().any(|c| snow[c.index()] > 0)
}

/// `getValue("spellCast")`: the trigger's spell, kept as the replacement effect's target.
fn the_spell(game: &mut Game, _: &mut dyn Decider, _: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let spell = game.resolving_item.as_ref().and_then(|i| i.cast_spell);
    Some(spell.map(|s| (Target::Obj(s), game.obj(s).zcc)).into_iter().collect())
}

/// That spell entering as a permanent, once (`discard()` after it applies).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    cx.left(game, 1) > 0 && matches!(cx.targets.first(), Some((Target::Obj(s), zcc)) if *s == id && game.obj(id).zcc <= zcc + 1)
}

/// Enters with an additional +1/+1 counter put on it by the trigger's controller.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else { return false };
    add_counters_by(game, id, "+1/+1", 1, Some(cx.controller));
    cx.set_left(game, 0);
    false
}
