//! Nature's Blessing: "{G}{W}, Discard a card: Put a +1/+1 counter on target creature or that creature gains
//! banding, first strike, or trample."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("NaturesBlessing.NaturesBlessingEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let choices = vec![
        "+1/+1 counter".to_string(),
        "Banding".to_string(),
        "First strike".to_string(),
        "Trample".to_string(),
    ];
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
    let ability = match picked.as_str() {
        "Banding" => Some(AbilityDef::BandingAbility),
        "First strike" => Some(AbilityDef::FirstStrikeAbility),
        "Trample" => Some(AbilityDef::TrampleAbility),
        _ => None,
    };
    if let Some(ab) = ability {
        let zcc = game.obj(target).zcc;
        Arc::make_mut(&mut game.grants).push(Grant {
            target,
            zcc,
            ability: ab,
            until_end_of_turn: false,
            until_turn_of: None,
        });
    } else {
        add_counters_by(game, target, "+1/+1", 1, Some(you));
    }
    Some(())
}
