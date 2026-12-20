//! Mirari: "Whenever you cast an instant or sorcery spell, you may pay {3}. If you do, copy that spell. You may
//! choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Mirari.MirariTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new DoIfCostPaid(new CopyTargetStackObjectEffect(true), new GenericManaCost(3)), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false, SetTargetPointer.SPELL)",
    any_batch,
)];
