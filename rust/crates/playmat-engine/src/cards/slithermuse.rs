//! Slithermuse: "When Slithermuse leaves the battlefield, choose an opponent. If that player has more cards in hand
//! than you, draw cards equal to the difference. Evoke {3}{U}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Slithermuse.SlithermuseEffect", apply)];

/// Has the controller choose an opponent (non-targeted); if that opponent has more cards in hand than the
/// controller, the controller draws the difference.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps = game.opponents_of(you);
    if opps.is_empty() {
        return Some(());
    }
    let q = Query::Target { players: opps.clone(), objs: Vec::new(), required: true };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Player(p) if opps.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        log::inform(
            game,
            format!(
                "{}: {} has chosen {}.",
                game.obj(cx.source_id()).name(),
                log::player(you),
                log::player(chosen),
            ),
        );
    }
    let diff = game.player(chosen).hand.len() as i32 - game.player(you).hand.len() as i32;
    if diff > 0 {
        draw(game, you, diff as usize);
    }
    Some(())
}
