//! Numa, Joraga Chieftain: "At the beginning of combat on your turn, you may pay {X}{X}. When you do, distribute X
//! +1/+1 counters among any number of target Elves."

use super::*;
use crate::card::{ManaCost, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("NumaJoragaChieftain.NumaJoragaChieftainEffect", apply)];

/// Asks whether to pay {X}{X}, announces X, pays {2X} mana (leaving tapped lands tapped if unpaid), and queues the
/// reflexive trigger distributing X +1/+1 counters among any number of target Elves.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !choose_use(game, d, you, "Pay {X}{X} to distribute X +1/+1 counters among Elves?")? {
        return Some(());
    }
    let x = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let cost = ManaCost { generic: (x as u32).saturating_mul(2), ..ManaCost::default() };
    if !pay_mana(game, d, you, &cost) {
        return if d.stopped() { None } else { Some(()) };
    }
    if x > 0 {
        let target = TargetDef::TargetPermanent {
            filter: Filter(vec![Pred::Subtype { s: "Elf".into() }]),
            min: 0,
            max: usize::MAX,
            distribute: Some(Amount::Fixed(x)),
            x_count: false,
            count: None,
        };
        let delayed = Delayed {
            rule: format!("distribute {x} +1/+1 counters among any number of target Elves"),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::DistributeCountersEffect],
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: vec![target],
            condition: None,
        };
        game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), x, ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}
