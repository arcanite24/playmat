//! Talus Paladin: "Whenever Talus Paladin or another Ally you control enters, you may have Allies you control gain
//! lifelink until end of turn, and you may put a +1/+1 counter on Talus Paladin."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TalusPaladin.TalusPaladinTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new TalusPaladinEffect(), StaticFilters.FILTER_CONTROLLED_CREATURE, false)",
        is_ally,
    ),
    Handler::effect("TalusPaladin.TalusPaladinEffect", apply),
];

fn is_ally(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(id) = t.entering else { return false };
    game.obj(id).controller == t.controller && game.has_subtype(id, "Ally")
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if choose_use(game, d, you, "Have Allies you control gain lifelink until end of turn?")? {
        let allies: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == you && game.has_subtype(id, "Ally"))
            .collect();
        for id in allies {
            let zcc = game.obj(id).zcc;
            Arc::make_mut(&mut game.grants).push(crate::state::Grant {
                target: id,
                zcc,
                ability: AbilityDef::LifelinkAbility,
                until_end_of_turn: true,
                until_turn_of: None,
            });
        }
    }
    if cx.source_on_battlefield(game) && choose_use(game, d, you, "Put a +1/+1 counter on Talus Paladin?")? {
        let src = cx.source_id();
        let n = counters_to_add(game, src, "+1/+1", 1, Some(you), false);
        if n > 0 {
            game.obj_mut(src).add_counters("+1/+1", n);
            note(game, EventKind::Counters, Some(you), None, Some(Target::Obj(src)), n);
            counters_put_triggers(game, src, "+1/+1", n, Some(you));
        }
    }
    Some(())
}
