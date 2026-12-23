//! Zaxara, the Exemplary: "Deathtouch. {T}: Add two mana of any one color. Whenever you cast a spell with {X} in
//! its mana cost, create a 0/0 green Hydra creature token, then put X +1/+1 counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "ZaxaraTheExemplary.ZaxaraTheExemplaryHydraTokenAbility",
        "new SpellCastControllerTriggeredAbility(new ZaxaraTheExemplaryHydraTokenEffect(), StaticFilters.FILTER_SPELL_A, false)",
        has_x_cost,
    ),
    Handler::effect("ZaxaraTheExemplary.ZaxaraTheExemplaryHydraTokenEffect", apply)
        .tokens(&["ZaxaraTheExemplaryHydraToken"]),
];

fn has_x_cost(game: &Game, t: &StackItem) -> bool {
    let Some(spell) = t.cast_spell else {
        return false;
    };
    game.obj(spell).def.cost.x > 0
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let x = cx
        .item
        .cast_spell
        .and_then(|s| game.stack.iter().find(|it| it.card == s && it.ability.is_none()).map(|it| it.x))
        .unwrap_or(0);
    let before = game.battlefield.to_vec();
    cx.create_tokens(game, d, token, 1);
    if x > 0 {
        let new_tokens: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|id| !before.contains(id) && game.obj(*id).token)
            .collect();
        for id in new_tokens {
            put_counters(game, id, "+1/+1", x, cx.controller());
        }
    }
    Some(())
}
