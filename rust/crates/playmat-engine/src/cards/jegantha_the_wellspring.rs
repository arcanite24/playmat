//! Jegantha, the Wellspring: "{T}: Add {W}{U}{B}{R}{G}. This mana can't be spent to pay generic mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::spend("JeganthaManaBuilder", spend)];

/// True when the cost being paid is colored (not purely generic mana).
fn spend(game: &Game, cx: &SpendCx) -> bool {
    let cost = if cx.ability {
        cx.ability_def(game).and_then(|a| {
            a.activated().and_then(|(_, _, _, cs, _)| {
                cs.iter().find_map(|c| {
                    if let CostDef::ManaCost { cost } = c {
                        ManaCost::parse(cost).ok()
                    } else {
                        None
                    }
                })
            })
        })
    } else {
        ManaCost::parse(&game.obj(cx.on).def.cost).ok()
    };
    cost.is_some_and(|mc| {
        mc.colored.iter().any(|&c| c > 0)
            || mc.phyrexian.iter().any(|&c| c > 0)
            || !mc.hybrid.is_empty()
            || !mc.hybrid_phyrexian.is_empty()
            || !mc.mono.is_empty()
    })
}
