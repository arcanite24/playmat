//! Stinging Study: "You draw X cards and you lose X life, where X is the mana value of a commander you own on the
//! battlefield or in the command zone."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StingingStudy.StingingStudyEffect", apply)];

/// Collects distinct mana values among commanders owned by the controller on the battlefield or in the command zone,
/// asks the controller to choose one if multiple differ, then draws that many cards and loses that much life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut mana_values: Vec<u32> = game
        .battlefield
        .iter()
        .chain(game.command.iter())
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.owner == you && o.is_commander
        })
        .map(|id| game.obj(id).def.mana_value())
        .collect();
    mana_values.sort_unstable();
    mana_values.dedup();

    let chosen_value = if mana_values.len() > 1 {
        let choices: Vec<String> = mana_values.iter().map(u32::to_string).collect();
        let q = Query::Choice { message: "Choose one".into(), choices: choices.clone() };
        let picked = loop {
            match ask(game, d, you, &q) {
                Answer::Text(t) if choices.contains(&t) => break t,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        picked.parse::<i32>().unwrap_or(0)
    } else {
        mana_values.first().copied().unwrap_or(0) as i32
    };

    if chosen_value == 0 {
        return Some(());
    }
    draw(game, you, chosen_value as usize);
    lose_life_by(game, you, chosen_value, Some(cx.source_id()), false);
    Some(())
}
