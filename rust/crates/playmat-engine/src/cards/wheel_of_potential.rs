//! Wheel of Potential: "You get {E}{E}{E}, then you may pay X {E}. Each player may exile their hand and draw X cards.
//! If X is 7 or more, you may play cards you own exiled this way until the end of your next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WheelOfPotential.WheelOfPotentialEffect", apply)];

/// Lets the controller pay X energy (after the spell's preceding energy gain), then in turn order each player may
/// exile their hand and draw X cards. If X >= 7, cards the controller owns exiled this way become playable until the
/// end of the controller's next turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let max = energy(game, you);
    let number_paid = if max <= 0 {
        0
    } else {
        loop {
            match ask(game, d, you, &Query::Amount { min: 0, max }) {
                Answer::Int(n) if (0..=max).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    if number_paid > 0 {
        add_energy(game, you, -number_paid);
    }
    let seats = game.seats();
    let mut exiled = Vec::new();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let msg = format!("Exile your hand and draw {number_paid}?");
        if !choose_use(game, d, p, &msg)? {
            if log::kept(game) {
                log::inform(game, format!("{} chose to not exile their hand", log::player(p)));
            }
            continue;
        }
        let hand = game.player(p).hand.clone();
        for c in hand {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile {
                exiled.push(c);
            }
        }
        if number_paid > 0 {
            draw(game, p, number_paid as usize);
        }
    }
    if number_paid >= 7 {
        let until = game.turn + game.seats() as u32;
        for c in exiled {
            if game.obj(c).zone == Zone::Exile && game.obj(c).owner == you {
                let o = game.obj_mut(c);
                o.may_play = Some((you, until));
                o.may_play_end_step = true;
                o.may_play_while = None;
                o.exiled_with = Some(cx.source);
            }
        }
    }
    Some(())
}
