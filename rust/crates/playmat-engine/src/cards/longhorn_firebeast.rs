//! Longhorn Firebeast: "When Longhorn Firebeast enters, any opponent may have it deal 5 damage to them. If a player
//! does, sacrifice Longhorn Firebeast."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LonghornFirebeast.LonghornFirebeastEffect", apply)];

/// Offers each opponent in turn the choice to take 5 damage from Longhorn Firebeast; the first who accepts takes 5
/// damage and Longhorn Firebeast is sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    for opp in game.opponents_of(cx.controller()) {
        let msg = format!("Make {} deal 5 damage to you?", game.obj(src).def.name);
        if choose_use(game, d, opp, &msg)? {
            if log::kept(game) {
                let line = format!(
                    "{} has chosen to receive 5 damage from {}",
                    log::player(opp),
                    log::object(game, src)
                );
                log::inform(game, line);
            }
            deal_damage(game, src, Target::Player(opp), 5, false);
            if cx.source_on_battlefield(game) {
                sacrifice(game, src);
            }
            return Some(());
        }
    }
    if log::kept(game) {
        let line = format!("5 damage wasn't dealt so {} won't be sacrificed.", log::object(game, src));
        log::inform(game, line);
    }
    Some(())
}
