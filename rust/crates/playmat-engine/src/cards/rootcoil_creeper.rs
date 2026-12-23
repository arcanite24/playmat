//! Rootcoil Creeper: "{T}: Add one mana of any color. Spend this mana only to cast spells from your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::spend("RootcoilCreeper.RootcoilCreeperManaBuilder", spend)];

fn spend(game: &Game, cx: &SpendCx) -> bool {
    if !cx.spell() {
        return false;
    }
    let o = game.obj(cx.on);
    if o.owner != cx.seat {
        return false;
    }
    if o.zone == Zone::Stack {
        o.cast_from == Some(Zone::Graveyard)
    } else {
        o.zone == Zone::Graveyard
    }
}
