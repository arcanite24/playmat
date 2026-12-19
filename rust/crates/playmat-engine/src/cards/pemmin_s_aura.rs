//! Pemmin's Aura: "{1}: Enchanted creature gets +1/-1 or -1/+1 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PemminsAura.PemminsAuraBoostEnchantedEffect", apply)];

const CHOICE_1: &str = "+1/-1";
const CHOICE_2: &str = "-1/+1";

/// Prompts the controller to choose +1/-1 or -1/+1 and boosts the enchanted creature until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Battlefield {
        return Some(());
    }
    let Some((creature, _)) = game.obj(src).attached_to else {
        return Some(());
    };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let q = Query::Choice {
        message: "Select how to boost".into(),
        choices: vec![CHOICE_1.to_string(), CHOICE_2.to_string()],
    };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if t == CHOICE_1 || t == CHOICE_2 => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if chosen == CHOICE_1 {
        boost(game, creature, 1, -1, Duration::EndOfTurn);
    } else {
        boost(game, creature, -1, 1, Duration::EndOfTurn);
    }
    Some(())
}
