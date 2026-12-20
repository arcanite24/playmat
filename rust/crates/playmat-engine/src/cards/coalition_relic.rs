//! Coalition Relic: "At the beginning of your precombat main phase, remove all charge counters from Coalition Relic.
//! Add one mana of any color for each charge counter removed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CoalitionRelic.CoalitionRelicEffect", apply)];

/// Removes all charge counters from the source permanent and lets its controller choose a color of mana for each
/// counter removed, then adds the accumulated mana to their pool.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let amount = game.obj(src).counter("charge");
    game.obj_mut(src).counters.retain(|(name, _)| name != "charge");
    if amount <= 0 {
        return Some(());
    }
    let names = ["White", "Blue", "Black", "Red", "Green"];
    let choices: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: "Choose a color".into(), choices };
    let you = cx.controller();
    let mut added = [0u32; 5];
    for _ in 0..amount {
        let color = loop {
            match ask(game, d, you, &q) {
                Answer::Text(t) => {
                    if let Some(i) = names.iter().position(|n| *n == t) {
                        break i;
                    }
                }
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        added[color] += 1;
    }
    let pool = &mut game.player_mut(you).mana_pool;
    for i in 0..5 {
        pool.colored[i] += added[i];
    }
    Some(())
}
