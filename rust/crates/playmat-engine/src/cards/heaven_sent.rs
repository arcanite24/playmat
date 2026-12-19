//! Heaven Sent: "III: Heaven Sent deals 1 damage to each opponent. Then if an opponent has 0 or less life, draw seven
//! cards. Otherwise, exile Heaven Sent and you may cast it this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeavenSent.HeavenSentEffect", apply)];

/// If any opponent has 0 or less life (including before SBAs run), draw seven cards; otherwise exile this permanent
/// and allow its controller to cast it this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opp_low = (0..game.seats()).any(|s| s != you && !game.is_ally(you, s) && game.player(s).life <= 0);
    if opp_low {
        draw(game, you, 7);
        return Some(());
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    game.move_to(src, Zone::Exile);
    if game.obj(src).zone == Zone::Exile {
        let turn = game.turn;
        let o = game.obj_mut(src);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        o.cast_only = true;
    }
    Some(())
}
