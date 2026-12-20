//! Greymond, Avacyn's Stalwart: "As Greymond enters the battlefield, choose two abilities from among first strike,
//! vigilance, and lifelink. Humans you control have each of the chosen abilities. As long as you control four or more
//! Humans, Humans you control get +2/+2."

use super::*;

const CHOICE_FS_VIG: &str = "First strike and vigilance";
const CHOICE_FS_LL: &str = "First strike and lifelink";
const CHOICE_VIG_LL: &str = "Vigilance and lifelink";
const MARK_PREFIX: &str = "rick: ";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GreymondAvacynsStalwart.RickSteadfastLeaderChooseEffect", choose),
    Handler::continuous(
        "GreymondAvacynsStalwart.RickSteadfastLeaderGainEffect",
        humans_you_control,
        Layer::Ability(chosen_abilities),
    ),
];

/// Prompts the controller to choose two abilities from among first strike, vigilance, and lifelink and records them
/// on the entering permanent.
fn choose(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let id = cx.source_id();
    let choices = vec![CHOICE_FS_VIG.to_string(), CHOICE_FS_LL.to_string(), CHOICE_VIG_LL.to_string()];
    let q = Query::Choice { message: "Choose two abilities".into(), choices: choices.clone() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let o = game.obj_mut(id);
    o.marks.retain(|m| !m.starts_with(MARK_PREFIX));
    o.marks.push(format!("{MARK_PREFIX}{chosen}"));
    o.add_info("chosen abilities", &format!("Chosen abilities: {chosen}"));
    Some(())
}

/// Matches Humans controlled by the source's controller (`FilterControlledPermanent(SubType.HUMAN)`).
fn humans_you_control(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.controller == cx.controller && game.has_subtype(id, "Human")
}

/// Grants the two abilities chosen as Greymond entered the battlefield.
fn chosen_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let Some(choice) = game.obj(cx.source).marks.iter().find_map(|m| m.strip_prefix(MARK_PREFIX)) else {
        return Vec::new();
    };
    match choice {
        CHOICE_FS_VIG => vec![AbilityDef::FirstStrikeAbility, AbilityDef::VigilanceAbility],
        CHOICE_FS_LL => vec![AbilityDef::FirstStrikeAbility, AbilityDef::LifelinkAbility],
        CHOICE_VIG_LL => vec![AbilityDef::VigilanceAbility, AbilityDef::LifelinkAbility],
        _ => Vec::new(),
    }
}
