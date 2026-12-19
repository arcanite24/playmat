//! Lim-Dul's Hex: "At the beginning of your upkeep, for each player, Lim-Dul's Hex deals 1 damage to that player unless
//! they pay {B} or {3}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LimDulsHex.LimDulsHexEffect", apply)];

/// For each player in turn order starting from the controller, deals 1 damage unless they choose to pay {B} or {3}.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let or_cost = CostDef::OrCost {
        costs: vec![CostDef::ManaCost { cost: "{B}".into() }, CostDef::ManaCost { cost: "{3}".into() }],
    };
    let players: Vec<Seat> =
        (0..game.seats()).map(|i| (you + i) % game.seats()).filter(|s| !game.player(*s).lost).collect();
    for p in players {
        let yes = choose_use(game, d, p, "Pay {B} or {3}?")?;
        let paid = if yes {
            let ok = pay_cost(game, d, p, src, &or_cost);
            if d.stopped() {
                return None;
            }
            ok
        } else {
            false
        };
        if !paid {
            if log::kept(game) {
                let line = format!(
                    "{} chooses not to pay {{B}} or {{3}} to prevent 1 damage from {}",
                    log::player(p),
                    log::object(game, src)
                );
                log::inform(game, line);
            }
            deal_damage(game, src, Target::Player(p), 1, false);
        } else if log::kept(game) {
            let line = format!(
                "{} chooses to pay {{B}} or {{3}} to prevent 1 damage from {}",
                log::player(p),
                log::object(game, src)
            );
            log::inform(game, line);
        }
    }
    Some(())
}
