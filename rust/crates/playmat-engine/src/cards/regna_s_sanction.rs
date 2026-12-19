//! Regna's Sanction: "For each player, choose friend or foe. Each friend puts a +1/+1 counter on each creature they
//! control. Each foe chooses one untapped creature they control, then taps the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RegnasSanction.RegnasSanctionEffect", apply)];

/// Chooses friend or foe for each player in turn order; foes each spare one untapped creature, friends add a +1/+1
/// counter to each creature they control, and foes' other creatures are tapped.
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
        let is_friend = choose_use(game, d, you, &format!("Is {} friend or foe?", log::player(p)))?;
        if is_friend {
            friends.push(p);
        } else {
            foes.push(p);
        }
    }
    let mut exempt = Vec::new();
    for &p in &foes {
        let untapped: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == p && game.has_type(o, CardType::Creature) && !game.obj(o).tapped)
            .collect();
        if !untapped.is_empty() {
            let picked = choose_cards(game, d, p, &untapped, &untapped, 1, 1, "untapped creature you control")?;
            if let Some(&keep) = picked.first() {
                exempt.push(keep);
            }
        }
    }
    let creatures: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&o| game.has_type(o, CardType::Creature)).collect();
    for c in &creatures {
        if friends.contains(&game.obj(*c).controller) {
            add_counters_by(game, *c, "+1/+1", 1, Some(you));
        }
    }
    for c in creatures {
        if foes.contains(&game.obj(c).controller) && !exempt.contains(&c) && game.obj(c).zone == Zone::Battlefield {
            tap(game, c);
        }
    }
    Some(())
}
