//! Suppression Ray: "Tap all creatures target player controls. You may pay X {E}, then choose up to X creatures tapped
//! this way. Put a stun counter on each of them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SuppressionRay.SuppressionRayTargetEffect", apply)];

/// Taps all untapped creatures target player controls, optionally pays X energy, then lets the controller choose up to
/// X creatures tapped this way and puts a stun counter on each of them.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == target_player && game.has_type(p, CardType::Creature))
        .collect();
    let mut tapped_this_way: Vec<(ObjId, u32)> = Vec::new();
    for c in creatures {
        if !game.obj(c).tapped {
            tap(game, c);
            if game.obj(c).tapped {
                tapped_this_way.push((c, game.obj(c).zcc));
            }
        }
    }
    let max_energy = energy(game, you);
    if max_energy <= 0 {
        return Some(());
    }
    let q = Query::Amount { min: 0, max: max_energy };
    let to_pay = loop {
        match ask(game, d, you, &q) {
            Answer::Int(n) if (0..=max_energy).contains(&n) => break n,
            Answer::Bool(false) => break 0,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if to_pay <= 0 {
        return Some(());
    }
    add_energy(game, you, -to_pay);
    let still: Vec<ObjId> = tapped_this_way
        .into_iter()
        .filter(|&(c, zcc)| game.obj(c).zone == Zone::Battlefield && game.obj(c).zcc == zcc)
        .map(|(c, _)| c)
        .collect();
    let chosen = choose_cards(game, d, you, &still, &still, 0, to_pay as usize, "creature tapped this way")?;
    for c in chosen {
        if game.obj(c).zone == Zone::Battlefield {
            add_counters_by(game, c, "stun", 1, Some(you));
        }
    }
    Some(())
}
