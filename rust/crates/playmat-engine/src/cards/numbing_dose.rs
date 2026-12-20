//! Numbing Dose: "Enchant artifact or creature. Enchanted permanent doesn't untap during its controller's untap step.
//! At the beginning of the upkeep of enchanted permanent's controller, that player loses 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "NumbingDose.NumbingDoseTriggeredAbility",
    "new BeginningOfUpkeepTriggeredAbility(TargetController.CONTROLLER_ATTACHED_TO, new LoseLifeTargetEffect(1), false)",
    any_batch,
)];
