//! Heretic's Punishment: "{3}{R}: Choose any target, then mill three cards. Heretic's Punishment deals damage to
//! that permanent or player equal to the highest mana value among the milled cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HereticsPunishment.HereticsPunishmentEffect", apply)];

/// Mills three cards and deals damage equal to the highest mana value among them to the targeted permanent or
/// player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    if !top.is_empty() {
        note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    }
    for &c in &top {
        game.move_to(c, Zone::Graveyard);
    }
    let max_mv = top.iter().map(|&c| game.obj(c).def.mana_value() as i32).max().unwrap_or(0);
    match cx.target(0) {
        Some(Target::Obj(p)) if game.obj(p).zone == Zone::Battlefield => {
            deal_damage(game, cx.source_id(), Target::Obj(p), max_mv, false);
        }
        Some(Target::Player(p)) => {
            deal_damage(game, cx.source_id(), Target::Player(p), max_mv, false);
        }
        _ => {}
    }
    Some(())
}
