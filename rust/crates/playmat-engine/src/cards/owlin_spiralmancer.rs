//! Owlin Spiralmancer: "Flying, vigilance. Whenever you cast your first spell with {X} in its mana cost each turn,
//! you may copy it. You may choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "OwlinSpiralmancer.OwlinSpiralmancerTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new CopyStackObjectEffect(), StaticFilters.FILTER_SPELL_A, true, SetTargetPointer.SPELL)",
    first_x_spell,
)];

fn first_x_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(spell) = item.cast_spell else {
        return false;
    };
    if game.obj(spell).def.cost.x == 0 {
        return false;
    }
    let first = game
        .watch
        .spells
        .iter()
        .find(|s| s.caster == item.controller && game.obj(s.card).def.cost.x > 0)
        .map(|s| s.card);
    first == Some(spell)
}
