//! Apostle's Blessing: "Target artifact or creature you control gains protection from artifacts or from the color
//! of your choice until end of turn."

use super::*;
use crate::card::{Color, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("ApostlesBlessing.ApostlesBlessingEffect", apply)];

const CHOICES: [&str; 6] = ["Artifacts", "White", "Blue", "Black", "Red", "Green"];

/// Prompts to choose artifacts or a color, then grants the targeted permanent protection from it until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = CHOICES.iter().map(|s| s.to_string()).collect();
    let q = Query::Choice { message: "Choose a color or artifacts".into(), choices };
    let picked = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some(i) = CHOICES.iter().position(|c| *c == t) {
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
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let ability = if picked == 0 {
        AbilityDef::ProtectionAbility {
            filter: Filter::of(vec![Pred::Type { t: CardType::Artifact }]),
            permanent_only: false,
        }
    } else {
        AbilityDef::ProtectionFromColorAbility { c: Color::ALL[picked - 1] }
    };
    grant(game, target, &ability);
    Some(())
}
