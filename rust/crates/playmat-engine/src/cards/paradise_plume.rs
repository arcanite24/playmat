//! Paradise Plume: "As Paradise Plume enters the battlefield, choose a color. Whenever a player casts a spell of the
//! chosen color, you may gain 1 life. {T}: Add one mana of the chosen color."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ParadisePlume.ParadisePlumeSpellCastTriggeredAbility",
    "new SpellCastAllTriggeredAbility(new GainLifeEffect(1), StaticFilters.FILTER_SPELL_A, true)",
    is_chosen_color,
)];

/// `SPELL_CAST` of a spell matching the color chosen as Paradise Plume entered.
/// Returns true on resolution because there is no intervening "if" clause.
fn is_chosen_color(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some((_, text)) = game.obj(t.card).info.iter().find(|(k, _)| k == "chosen color") else {
        return false;
    };
    let names = ["White", "Blue", "Black", "Red", "Green"];
    let Some(k) = names.iter().position(|n| text.contains(&format!("Chosen color: {n}"))) else {
        return false;
    };
    let chosen = Color::ALL[k];
    t.cast_spell.is_some_and(|s| game.colors(s).contains(&chosen))
}
