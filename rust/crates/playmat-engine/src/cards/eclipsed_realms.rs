//! Eclipsed Realms: "{T}: Add one mana of any color. Spend this mana only to cast a spell of the chosen type or
//! activate an ability of a source of the chosen type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::spend("EclipsedRealms.EclipsedRealmsManaBuilder", spend)];

fn spend(game: &Game, cx: &SpendCx) -> bool {
    let Some(chosen) = game.obj(cx.source).chosen_type.as_deref() else {
        return false;
    };
    game.has_subtype(cx.on, chosen)
}
