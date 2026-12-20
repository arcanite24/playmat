//! Browbeat: "Any player may have Browbeat deal 5 damage to them. If no one does, target player draws three cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Browbeat.BrowbeatDrawEffect", apply)];

/// Asks every living player in turn order starting from the controller whether to take 5 damage; if none do, target
/// player draws three cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Stack || cx.item.ability.is_some() || cx.item.delayed.is_some() {
        return Some(());
    }
    let name = game.obj(src).def.name.clone();
    let n = game.seats();
    let order: Vec<Seat> = (0..n).map(|k| (cx.controller() + k) % n).filter(|s| !game.player(*s).lost).collect();
    let mut draw_cards = true;
    for seat in order {
        let msg = format!("Have {name} deal 5 damage to you?");
        if choose_use(game, d, seat, &msg)? {
            draw_cards = false;
            deal_damage(game, src, Target::Player(seat), 5, false);
        }
    }
    if draw_cards {
        if let Some(tp) = cx.player(0) {
            dredge_or_draw(game, d, tp, 3);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
