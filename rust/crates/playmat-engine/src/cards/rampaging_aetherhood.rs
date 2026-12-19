//! Rampaging Aetherhood: "At the beginning of your upkeep, you get an amount of {E} equal to this creature's power.
//! Then you may pay one or more {E}. If you do, put that many +1/+1 counters on this creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RampagingAetherhood.RampagingAetherhoodEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let power = game.power_toughness(cx.source_id()).0;
    if power > 0 {
        add_energy(game, you, power);
    }
    let total = energy(game, you);
    if total > 0
        && choose_use(game, d, you, "Pay one or more {E}? Put that many +1/+1 counters on this creature")?
    {
        let pay = if total == 1 {
            1
        } else {
            let q = Query::Amount { min: 1, max: total };
            loop {
                match ask(game, d, you, &q) {
                    Answer::Int(n) if (1..=total).contains(&n) => break n,
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            }
        };
        if energy(game, you) >= pay {
            add_energy(game, you, -pay);
            if cx.source_on_battlefield(game) {
                add_counters_by(game, cx.source_id(), "+1/+1", pay, Some(you));
            }
        }
    }
    Some(())
}
