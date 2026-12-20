//! Curse of Wizardry: "As Curse of Wizardry enters, choose a color. Whenever a player casts a spell of the chosen
//! color, that player loses 1 life."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "CurseOfWizardry.CurseOfWizardryPlayerCastsSpellChosenColorTriggeredAbility",
    "new SpellCastAllTriggeredAbility(new LoseLifeTargetEffect(1), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.PLAYER)",
    of_chosen_color,
)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// The color `ChooseColorEffect` chose as Curse of Wizardry entered (its "Chosen color: X" info line)
fn chosen(game: &Game, id: ObjId) -> Option<Color> {
    let (_, line) = game.obj(id).info.iter().find(|(k, _)| k == "chosen color")?;
    NAMES.iter().position(|n| line.contains(&format!("Chosen color: {n}"))).map(|k| Color::ALL[k])
}

/// Checks `checkTrigger` when the spell is cast; returns true on resolution so the trigger still resolves if Curse
/// of Wizardry left the battlefield in response.
fn of_chosen_color(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let (Some(spell), Some(c)) = (item.cast_spell, chosen(game, item.card)) else { return false };
    game.colors(spell).contains(&c)
}
