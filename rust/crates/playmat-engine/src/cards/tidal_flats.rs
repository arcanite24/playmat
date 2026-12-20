//! Tidal Flats: "{U}{U}: For each attacking creature without flying, its controller may pay {1}. If they don't,
//! creatures you control blocking that creature gain first strike until end of turn."

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[Handler::effect("TidalFlats.TidalFlatsEffect", apply)];

/// For each attacking creature without flying controlled by the active player, asks them whether to pay {1}; if they
/// don't, creatures you control blocking that creature gain first strike until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(active) = game.active else { return Some(()) };
    let attackers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == active
                && game.has_type(p, CardType::Creature)
                && o.attacking.is_some()
                && !game.has_ability(p, &AbilityDef::FlyingAbility)
        })
        .collect();
    let Ok(cost) = ManaCost::parse("{1}") else { return Some(()) };
    let mut affected: Vec<ObjId> = Vec::new();
    for perm in attackers {
        let message = format!(
            "Pay {{1}} for {}? If you don't, creatures {} controls blocking it gain first strike until end of turn.",
            log::object(game, perm),
            log::player(you)
        );
        if choose_use(game, d, active, &message)? {
            if !pay_mana(game, d, active, &cost) {
                if d.stopped() {
                    return None;
                }
                affected.push(perm);
            }
        } else {
            affected.push(perm);
        }
    }
    let bf: Vec<ObjId> = game.battlefield.iter().copied().collect();
    for perm in affected {
        for &b in &bf {
            let o = game.obj(b);
            if o.controller == you && o.blocking.contains(&perm) {
                let zcc = o.zcc;
                Arc::make_mut(&mut game.grants).push(Grant {
                    target: b,
                    zcc,
                    ability: AbilityDef::FirstStrikeAbility,
                    until_end_of_turn: true,
                    until_turn_of: None,
                });
            }
        }
    }
    Some(())
}
