//! Convincing Mirage: "Enchant land. As Convincing Mirage enters the battlefield, choose a basic land type.
//! Enchanted land is the chosen type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ConvincingMirage.ConvincingMirageContinousEffect",
    affects,
    Layer::SetSubTypes(chosen_subtypes),
)
.and_layers(&[Layer::LoseAllAbilities, Layer::Ability(chosen_mana_ability)])];

/// Reads the basic land type recorded by `ChooseBasicLandTypeEffect` in `obj.info`.
fn chosen_land_type(game: &Game, source: ObjId) -> Option<&'static str> {
    let (_, val) = game.obj(source).info.iter().find(|(k, _)| k == "chosen color")?;
    let text = val.strip_prefix("<font color = 'blue'>").unwrap_or(val);
    let text = text.strip_suffix("</font>").unwrap_or(text);
    let land = text.strip_prefix("Chosen basic land type: ")?;
    ["Plains", "Island", "Swamp", "Mountain", "Forest"].into_iter().find(|t| *t == land)
}

/// Matches the land this Aura is attached to once a basic land type has been chosen.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    chosen_land_type(game, cx.source).is_some() && game.attached(cx.source) == Some(id)
}

/// Replaces the enchanted land's subtypes with only the chosen basic land type.
fn chosen_subtypes(game: &Game, cx: &StaticCx, _: ObjId) -> Option<Vec<String>> {
    chosen_land_type(game, cx.source).map(|t| vec![t.to_string()])
}

/// Grants the intrinsic mana ability matching the chosen basic land type.
fn chosen_mana_ability(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    let Some(t) = chosen_land_type(game, cx.source) else { return Vec::new() };
    let ability = match t {
        "Plains" => AbilityDef::WhiteManaAbility { effects: Vec::new(), cost: Vec::new() },
        "Island" => AbilityDef::BlueManaAbility { effects: Vec::new(), cost: Vec::new() },
        "Swamp" => AbilityDef::BlackManaAbility { effects: Vec::new(), cost: Vec::new() },
        "Mountain" => AbilityDef::RedManaAbility { effects: Vec::new(), cost: Vec::new() },
        _ => AbilityDef::GreenManaAbility { effects: Vec::new(), cost: Vec::new() },
    };
    vec![ability]
}
