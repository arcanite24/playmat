//! Turnabout: "Choose artifact, creature, or land. Tap all untapped permanents of the chosen type target player
//! controls, or untap all tapped permanents of that type that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Turnabout.TurnaboutEffect", apply)];

/// Prompts the controller to choose Artifact, Creature, or Land and Tap or Untap, then applies that to every
/// matching permanent the target player controls.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let choices = vec!["Artifact".to_string(), "Creature".to_string(), "Land".to_string()];
    let q = Query::Choice { message: "Choose card type to tap or untap".into(), choices };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    let card_type = match chosen.as_str() {
        "Artifact" => CardType::Artifact,
        "Creature" => CardType::Creature,
        "Land" => CardType::Land,
        _ => return Some(()),
    };
    let should_tap = ask_choice_bool(game, d, you, "Tap or untap?".into(), "Tap", "Untap")?;
    let permanents: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == target && game.has_type(p, card_type))
        .collect();
    for p in permanents {
        if game.obj(p).zone != Zone::Battlefield {
            continue;
        }
        if should_tap {
            tap(game, p);
        } else {
            untap_permanent(game, p);
        }
    }
    Some(())
}
