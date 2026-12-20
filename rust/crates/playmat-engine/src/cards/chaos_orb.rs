//! Chaos Orb: "{1}, {T}: If Chaos Orb is on the battlefield, choose a nontoken permanent, then a number between 1 and
//! 20 is generated at random. If the number is 4 or more, destroy the chosen permanent. Then destroy Chaos Orb."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChaosOrb.ChaosOrbEffect", apply)];

/// chooses a nontoken permanent, generates a random 1..=20 result without roll interaction, and destroys it on 4+
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && !o.token
        })
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards_rounds(game, d, you, &possible, 1, 1)?;
    let Some(&perm) = chosen.first() else { return Some(()) };
    if log::kept(game) {
        let line = format!(
            "{} has chosen {} (source: {})",
            log::player(you),
            log::object(game, perm),
            log::object(game, src)
        );
        log::inform(game, line);
    }
    // Java calls player.rollDieResult(20, game), which is RandomUtil.nextInt(20) + 1 with no roll triggers
    let result = game.rng.next_int_bound(20) + 1;
    if log::kept(game) {
        let line = format!("The random number is {result} (source: {})", log::object(game, src));
        log::inform(game, line);
    }
    if result >= 4 && game.obj(perm).zone == Zone::Battlefield {
        destroy(game, perm);
    }
    Some(())
}
