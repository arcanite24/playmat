//! Tam, Mindful First-Year: "Each other creature you control has hexproof from each of its colors. {T}: Target
//! creature you control becomes all colors until end of turn."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "TamMindfulFirstYear.TamMindfulFirstYearEffect",
        affects,
        Layer::Ability(abilities),
    ),
    Handler::effect("TamMindfulFirstYear.BecomesColorTargetEffect", becomes_all_colors).args(&["text", "text"]),
];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    id != cx.source
        && o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(id, CardType::Creature)
}

fn abilities(game: &Game, _cx: &StaticCx, id: ObjId) -> Vec<AbilityDef> {
    game.colors(id)
        .into_iter()
        .map(|c| {
            let from = match c {
                Color::W => "white",
                Color::U => "blue",
                Color::B => "black",
                Color::R => "red",
                Color::G => "green",
            };
            AbilityDef::HexproofFromAbility {
                rule: format!("hexproof from {from}"),
                from: from.to_string(),
            }
        })
        .collect()
}

fn becomes_all_colors(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone == Zone::Battlefield {
        let zcc = game.obj(target).zcc;
        game.color_overrides
            .push((target, zcc, Color::ALL.to_vec(), false, true));
    }
    Some(())
}
