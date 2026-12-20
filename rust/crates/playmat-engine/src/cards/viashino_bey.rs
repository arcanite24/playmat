//! Viashino Bey: "If Viashino Bey attacks, all creatures you control attack if able."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ViashinoBey.ViashinoBeyEffect", apply)];

/// For each creature the controller controls, chooses an opponent if there is more than one and declares that
/// creature as attacking that opponent if it can attack.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && game.has_type(p, CardType::Creature))
        .collect();
    let mut chosen_defender: Option<Seat> = None;
    for perm in creatures {
        if game.obj(perm).zone != Zone::Battlefield {
            continue;
        }
        let opps = game.opponents_of(you);
        if opps.is_empty() {
            return Some(());
        }
        let defender = if opps.len() > 1 {
            if let Some(prev) = chosen_defender.filter(|p| opps.contains(p)) {
                prev
            } else {
                let q = Query::Target { players: opps.clone(), objs: Vec::new(), required: true };
                let picked = loop {
                    match ask(game, d, you, &q) {
                        Answer::Player(p) if opps.contains(&p) => break p,
                        Answer::Stop => return None,
                        _ => {}
                    }
                };
                chosen_defender = Some(picked);
                picked
            }
        } else {
            let only = opps[0];
            chosen_defender = Some(only);
            only
        };
        if can_attack(game, you, perm) {
            attack(game, perm, defender, None);
        }
    }
    Some(())
}
