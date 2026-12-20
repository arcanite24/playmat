//! Cataclysm: "Each player chooses from the permanents they control an artifact, a creature, an enchantment, and a
//! land, then sacrifices the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Cataclysm.CataclysmEffect", apply)];

/// Players still in the game, from `you` in turn order (`getPlayersInRange`).
fn in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|p| !game.player(*p).lost).collect()
}

/// Each player chooses an artifact, a creature, an enchantment, and a land they control (if they have one), then all
/// other permanents on the battlefield are sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let rule = item_rule(game, cx.item);
    let mut chosen: Vec<ObjId> = Vec::new();
    for p in in_range(game, cx.controller()) {
        for t in [CardType::Artifact, CardType::Creature, CardType::Enchantment, CardType::Land] {
            let possible: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&o| game.obj(o).controller == p && game.has_type(o, t))
                .collect();
            if possible.is_empty() {
                continue;
            }
            let picked = choose_cards(game, d, p, &possible, &possible, 1, 1, &rule)?;
            if let Some(&o) = picked.first() {
                if game.obj(o).zone == Zone::Battlefield {
                    chosen.push(o);
                }
            }
        }
    }
    let all: Vec<ObjId> = game.battlefield.iter().copied().collect();
    for o in all {
        if !chosen.contains(&o) {
            sacrifice(game, o);
        }
    }
    Some(())
}
