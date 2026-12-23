//! Emergent Woodwurm: "Backup 3. Whenever this creature attacks, look at the top X cards of your library, where X is
//! its power. You may put a permanent card with mana value X or less from among them onto the battlefield. Put the
//! rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("EmergentWoodwurm.EmergentWoodwurmPredicate", mv_le_source_power)];

fn mv_le_source_power(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    let power = game.power_toughness(src).0;
    game.obj(id).def.mana_value() as i32 <= power
}
