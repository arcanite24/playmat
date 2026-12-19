//! Virtus's Maneuver: "For each player, choose friend or foe. Each friend returns a creature card from their
//! graveyard to their hand. Each foe sacrifices a creature they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VirtussManeuver.VirtussManeuverEffect", apply)];

/// Chooses friend or foe for each player in turn order; friends choose a creature card from their graveyard to
/// return to hand, then all chosen cards return; foes choose a creature to sacrifice, then all are sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut friends = Vec::new();
    let mut foes = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        if choose_use(game, d, you, &format!("Is {} friend or foe?", log::player(p)))? {
            friends.push(p);
        } else {
            foes.push(p);
        }
    }
    let rule = item_rule(game, cx.item);
    let mut to_return: Vec<ObjId> = Vec::new();
    for &p in &friends {
        let gy = game.player(p).graveyard.clone();
        let creatures: Vec<ObjId> =
            gy.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
        if creatures.is_empty() {
            continue;
        }
        if let Some(&card) = choose_cards(game, d, p, &gy, &creatures, 1, 1, &rule)?.first() {
            to_return.push(card);
        }
    }
    for card in to_return {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Hand);
        }
    }
    let mut to_sac: Vec<ObjId> = Vec::new();
    for &p in &foes {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == p && game.has_type(o, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        if let Some(&perm) = choose_cards(game, d, p, &creatures, &creatures, 1, 1, &rule)?.first() {
            to_sac.push(perm);
        }
    }
    for perm in to_sac {
        if game.obj(perm).zone == Zone::Battlefield {
            sacrifice(game, perm);
        }
    }
    Some(())
}
