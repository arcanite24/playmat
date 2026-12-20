//! Vexing Devil: "When this creature enters, any opponent may have it deal 4 damage to them. If a player does,
//! sacrifice this creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VexingDevil.VexingDevilEffect", apply)];

/// Asks each opponent in turn order whether to take 4 damage from Vexing Devil; the first who accepts takes 4 damage
/// and Vexing Devil is sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let name = log::object(game, src);
    let msg = format!("Make {name} deal 4 damage to you?");
    for opp in game.opponents_of(cx.controller()) {
        if choose_use(game, d, opp, &msg)? {
            deal_damage(game, src, Target::Player(opp), 4, false);
            sacrifice(game, src);
            return Some(());
        }
    }
    Some(())
}
