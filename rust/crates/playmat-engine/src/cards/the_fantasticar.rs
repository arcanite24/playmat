//! The Fantasticar: "Whenever you cast your fourth noncreature spell each turn, you may sacrifice The Fantasticar. If
//! you do, create four 4/4 colorless Construct artifact creature tokens with flying and haste."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TheFantasticar.TheFantasticarTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new DoIfCostPaid(new CreateTokenEffect(new FantasticarConstructToken(), 4), new SacrificeSourceCost()), StaticFilters.FILTER_SPELL_NON_CREATURE, false, SetTargetPointer.SPELL)",
    is_fourth_noncreature,
)];

fn is_fourth_noncreature(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(spell)) = item.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    let mut noncreatures = game.turn_watch.spells.iter().filter(|s| s.caster == item.controller && !s.creature);
    noncreatures.nth(3).is_some_and(|s| s.card == spell)
}
