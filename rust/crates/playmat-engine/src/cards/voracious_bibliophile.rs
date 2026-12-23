//! Voracious Bibliophile: "Flying, vigilance. Whenever you cast a spell with one or more targets, draw that many
//! cards."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "VoraciousBibliophile.VoraciousBibliophileTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new VoraciousBibliophileEffect(), StaticFilters.FILTER_SPELL_A, false)",
        has_targets,
    ),
    Handler::effect("VoraciousBibliophile.VoraciousBibliophileEffect", apply),
];

fn target_count(game: &Game, spell: ObjId) -> usize {
    game.stack
        .iter()
        .find(|it| it.card == spell && it.ability.is_none())
        .map_or(0, |it| it.targets.iter().map(Vec::len).sum())
}

fn has_targets(game: &Game, t: &StackItem) -> bool {
    t.cast_spell.is_some_and(|s| target_count(game, s) > 0)
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell else {
        return Some(());
    };
    let n = target_count(game, spell);
    for _ in 0..n {
        draw_one(game, cx.controller(), &[]);
    }
    Some(())
}
