//! Eowyn, Lady of Rohan: "At the beginning of combat on your turn, target creature gains your choice of first strike or
//! vigilance until end of turn. If that creature is equipped, it gains first strike and vigilance until end of turn
//! instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EowynLadyOfRohan.EowynLadyOfRohanEffect", apply)];

/// Grants first strike and vigilance if the target creature is equipped; otherwise lets the controller choose one.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let equipped = game.attachments(target).any(|a| game.has_subtype(a, "Equipment"));
    if equipped {
        grant(game, target, &AbilityDef::FirstStrikeAbility);
        grant(game, target, &AbilityDef::VigilanceAbility);
        return Some(());
    }
    let you = cx.controller();
    let first_strike = loop {
        match ask(game, d, you, &Query::YesNo { message: "Choose first strike or vigilance".into() }) {
            Answer::Bool(b) => break b,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let ability = if first_strike { AbilityDef::FirstStrikeAbility } else { AbilityDef::VigilanceAbility };
    grant(game, target, &ability);
    Some(())
}
