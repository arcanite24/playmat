//! Wild Mammoth: "At the beginning of your upkeep, if a player controls more creatures than each other player, the
//! player who controls the most creatures gains control of Wild Mammoth."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WildMammoth.WildMammothEffect", apply)];

/// If a single player strictly controls more creatures than every other player and is not the current controller,
/// that player gains control of this permanent permanently.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let seats = game.seats();
    let mut counts: Vec<(Seat, usize)> = Vec::new();
    let mut max_creatures = 0usize;
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let n = game
            .battlefield
            .iter()
            .filter(|&&perm| {
                !game.obj(perm).phased_out
                    && game.obj(perm).controller == p
                    && game.has_type(perm, CardType::Creature)
            })
            .count();
        if n > max_creatures {
            max_creatures = n;
        }
        counts.push((p, n));
    }
    let mut leader: Option<Seat> = None;
    let mut tie = false;
    for (p, n) in counts {
        if n == max_creatures {
            if leader.is_none() {
                leader = Some(p);
            } else {
                tie = true;
                break;
            }
        }
    }
    if let Some(new_ctrl) = leader {
        if !tie && new_ctrl != you {
            let src = cx.source_id();
            let zcc = game.obj(src).zcc;
            game.control_changes.push(crate::state::ControlChange {
                target: src,
                zcc,
                to: new_ctrl,
                before: you,
                until: crate::state::ControlUntil::Forever,
            });
            set_controller(game, src, new_ctrl);
            refresh_control(game);
        }
    }
    Some(())
}
