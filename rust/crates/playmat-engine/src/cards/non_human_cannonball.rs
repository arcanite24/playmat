//! Non-Human Cannonball: "When Non-Human Cannonball dies, roll a six-sided die. If the result is 4 or less,
//! Non-Human Cannonball deals that much damage to you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NonHumanCannonball.NonHumanCannonballEffect", apply)];

/// Rolls a d6; if the result is 4 or less, deals that much damage from this source to its controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let result = roll_die(game, you, 6, src);
    if log::kept(game) {
        log::inform(game, format!("[Roll a die] {} rolled a d6, result: {result}", log::player(you)));
    }
    if result <= 4 {
        deal_damage(game, src, Target::Player(you), result, false);
    }
    Some(())
}
