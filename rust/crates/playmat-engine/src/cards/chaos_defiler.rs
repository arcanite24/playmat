//! Chaos Defiler: "Battle Cannon: When Chaos Defiler enters or dies, for each opponent, choose a nonland permanent
//! that player controls. Destroy one of them chosen at random."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChaosDefiler.ChaosDefilerEffect", apply)];

/// For each opponent who controls a nonland permanent, chooses one, then destroys one of the chosen permanents at
/// random.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut picked: Vec<ObjId> = Vec::new();
    for opp in game.opponents_of(controller) {
        let possible: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|p| {
                let o = game.obj(*p);
                o.controller == opp && !o.phased_out && !game.has_type(*p, CardType::Land)
            })
            .collect();
        if possible.is_empty() {
            continue;
        }
        let chosen = choose_cards(
            game,
            d,
            controller,
            &possible,
            &possible,
            1,
            1,
            "Choose a nonland permanent that player controls",
        )?;
        if let Some(&p) = chosen.first() {
            if !picked.contains(&p) {
                picked.push(p);
            }
        }
    }
    if !picked.is_empty() {
        let idx = if picked.len() > 1 { game.rng.next_int_bound(picked.len() as i32) as usize } else { 0 };
        let victim = picked[idx];
        destroy(game, victim);
    }
    Some(())
}
