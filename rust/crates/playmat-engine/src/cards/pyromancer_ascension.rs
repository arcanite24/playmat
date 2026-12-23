//! Pyromancer Ascension: "Whenever you cast an instant or sorcery spell that has the same name as a card in your
//! graveyard, you may put a quest counter on Pyromancer Ascension. Whenever you cast an instant or sorcery spell while
//! Pyromancer Ascension has two or more quest counters on it, you may copy that spell. You may choose new targets for
//! the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "PyromancerAscension.PyromancerAscensionQuestTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new AddCountersSourceEffect(CounterType.QUEST.createInstance()), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, true, SetTargetPointer.SPELL)",
        same_name_in_gy,
    ),
    Handler::trigger(
        "PyromancerAscension.PyromancerAscensionCopyTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new CopyTargetStackObjectEffect(true), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, true, SetTargetPointer.SPELL)",
        has_two_quest_counters,
    ),
];

fn same_name_in_gy(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(spell)) = item.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    let name = game.obj(spell).name();
    game.player(item.controller).graveyard.iter().any(|&c| game.obj(c).name() == name)
}

fn has_two_quest_counters(game: &Game, item: &StackItem) -> bool {
    game.obj(item.card).zone == Zone::Battlefield && game.obj(item.card).counter("quest") >= 2
}
