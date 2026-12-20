//! `SacrificeOpponentsUnlessPayEffect(int)`: "each opponent sacrifices a permanent of their choice unless they pay
//! {N}." (Rishadan Brigand, Rishadan Cutpurse, Rishadan Footpad)

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SacrificeOpponentsUnlessPayEffect", apply).args(&["int"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = cx.arg_int(0)?;
    let cost_text = format!("{{{amount}}}");
    let cost = ManaCost::parse(&cost_text).ok()?;
    let n = game.seats();
    let opponents: Vec<Seat> =
        (0..n).map(|i| (you + i) % n).filter(|&p| p != you && !game.player(p).lost).collect();
    let message = format!("Pay {cost_text} to avoid sacrificing a permanent?");
    let mut to_sacrifice: Vec<ObjId> = Vec::new();
    for p in opponents {
        let paid = if choose_use(game, d, p, &message)? {
            let ok = pay_mana(game, d, p, &cost);
            if d.stopped() {
                return None;
            }
            ok
        } else {
            false
        };
        if paid {
            if log::kept(game) {
                log::inform(
                    game,
                    format!("{} chooses to pay {cost_text} to prevent the sacrifice effect", log::player(p)),
                );
            }
            continue;
        }
        if log::kept(game) {
            log::inform(
                game,
                format!("{} chooses not to pay {cost_text} to prevent the sacrifice effect", log::player(p)),
            );
        }
        let possible: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                let obj = game.obj(o);
                obj.controller == p && !obj.phased_out && !cant_be_sacrificed(game, o)
            })
            .collect();
        if possible.is_empty() {
            continue;
        }
        to_sacrifice.extend(choose_cards(game, d, p, &possible, &possible, 1, 1, "sacrifice")?);
    }
    for o in to_sacrifice {
        if game.obj(o).zone == Zone::Battlefield {
            sacrifice(game, o);
        }
    }
    Some(())
}
