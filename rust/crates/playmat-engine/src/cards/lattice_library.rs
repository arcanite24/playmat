//! Lattice Library: "When Lattice Library enters and whenever you cast your first spell with {X} in its mana cost
//! each turn, create a 0/0 green and blue Fractal creature token. Put a number of +1/+1 counters on it equal to the
//! number of study counters on Lattice Library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "LatticeLibrary.LatticeLibraryTriggeredAbility",
    r#"new OrTriggeredAbility(Zone.BATTLEFIELD, FractalToken.getEffect(new CountersSourceCount(CounterType.STUDY), ". Put a number of +1/+1 counters on it equal to the number of study counters on {this}"), new EntersBattlefieldTriggeredAbility(null), new SpellCastControllerTriggeredAbility(null, StaticFilters.FILTER_SPELL_A, false))"#,
    enters_or_first_x_spell,
)];

fn enters_or_first_x_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(spell) = item.cast_spell else {
        return true;
    };
    if game.obj(spell).def.cost.x == 0 {
        return false;
    }
    let first_x = game
        .watch
        .spells
        .iter()
        .filter(|s| s.caster == item.controller && game.obj(s.card).def.cost.x > 0)
        .map(|s| s.card)
        .next();
    first_x == Some(spell)
}
