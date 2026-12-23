//! Void Mirror: "Whenever a player casts a spell, if no colored mana was spent to cast it, counter that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("VoidMirror.VoidMirrorPredicate", no_colored_mana),
    Handler::effect("VoidMirror.VoidMirrorEffect", apply),
];

/// Whether no colored mana was spent to cast the spell.
fn no_colored_mana(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.obj(id).spent_colors.iter().sum::<u32>() < 1
}

/// Counters the triggering spell.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell else {
        return Some(());
    };
    cx.run_on(game, d, &[EffectDef::CounterTargetEffect], vec![Target::Obj(spell)]);
    Some(())
}
