//! Cabal Shrine: "Whenever a player casts a spell, that player discards X cards, where X is the number of cards in
//! all graveyards with the same name as that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CabalShrine.CabalShrineTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new CabalShrineEffect(), StaticFilters.FILTER_SPELL, false, SetTargetPointer.SPELL)",
        any_batch,
    ),
    Handler::effect("CabalShrine.CabalShrineEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell.or_else(|| cx.obj(0)) else {
        return Some(());
    };
    let obj = game.obj(spell);
    let caster = obj.controller;
    let name = if obj.zone == Zone::Stack {
        obj.def.name.clone()
    } else {
        obj.lki_def.as_ref().unwrap_or(&obj.def).name.clone()
    };
    let count: i32 = (0..game.seats())
        .flat_map(|s| game.player(s).graveyard.iter().copied())
        .filter(|&c| game.obj(c).def.name == name)
        .count() as i32;
    if count > 0 {
        discard(game, d, caster, count);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
