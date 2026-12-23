//! Aven Shrine: "Whenever a player casts a spell, that player gains X life, where X is the number of cards in all
//! graveyards with the same name as that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "AvenShrine.AvenShrineTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new AvenShrineEffect(), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.SPELL)",
        any_batch,
    ),
    Handler::effect("AvenShrine.AvenShrineEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let caster = game.obj(spell).controller;
    let name = game.obj(spell).def.name.clone();
    let mut count = 0i32;
    for p in 0..game.seats() {
        for &c in game.player(p).graveyard.iter() {
            if game.obj(c).def.name == name {
                count += 1;
            }
        }
    }
    if count > 0 {
        gain_life(game, caster, count);
    }
    Some(())
}
