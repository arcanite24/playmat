//! Pia Nalaar, Chief Mechanic: "Whenever one or more artifact creatures you control deal combat damage to a player,
//! you get {E}{E}. At the beginning of your end step, you may pay one or more {E}. If you do, create an X/X
//! colorless Vehicle artifact token named Nalaar Aetherjet with flying and crew 2, where X is the amount of {E}
//! spent this way."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PiaNalaarChiefMechanic.PiaNalaarChiefMechanicEffect", apply).tokens(&["NalaarAetherjetToken"]),
];

/// Pays one or more energy counters and creates an X/X Nalaar Aetherjet Vehicle token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let total = energy(game, you);
    if total < 1 {
        return Some(());
    }
    let amount = if total == 1 {
        1
    } else {
        loop {
            match ask(game, d, you, &Query::Amount { min: 1, max: total }) {
                Answer::Int(n) if (1..=total).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    add_energy(game, you, -amount);
    let Some(base) = cx.tokens.first() else { return Some(()) };
    let mut token = base.clone();
    token.power = amount;
    token.toughness = amount;
    cx.create_tokens(game, d, &token, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}
