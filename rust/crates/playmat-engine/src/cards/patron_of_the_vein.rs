//! Patron of the Vein: "Whenever a creature an opponent controls dies, exile it and put a +1/+1 counter on each
//! Vampire you control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "PatronOfTheVein.PatronOfTheVeinCreatureDiesTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new PatronOfTheVeinExileCreatureEffect(), false, StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE, true)",
        any_batch,
    ),
    Handler::effect("PatronOfTheVein.PatronOfTheVeinExileCreatureEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if let Some(card) = cx.obj(0) {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Exile);
        }
    }
    let vampires: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_subtype(o, "Vampire"))
        .collect();
    for v in vampires {
        add_counters_by(game, v, "+1/+1", 1, Some(you));
    }
    Some(())
}
