//! Realmwright: "As Realmwright enters, choose a basic land type. Lands you control are the chosen type in addition
//! to their other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Realmwright.RealmwrightEffect",
    affects,
    Layer::Type(chosen_type),
)
.and_layers(&[Layer::Ability(chosen_mana_ability)])];

/// The basic land type recorded by `ChooseBasicLandTypeEffect` in `obj.info`.
fn chosen_land_type(game: &Game, source: ObjId) -> Option<&'static str> {
    let (_, val) = game.obj(source).info.iter().find(|(k, _)| k == "chosen color")?;
    let text = val.strip_prefix("<font color = 'blue'>").unwrap_or(val);
    let text = text.strip_suffix("</font>").unwrap_or(text);
    let land = text.strip_prefix("Chosen basic land type: ")?;
    ["Plains", "Island", "Swamp", "Mountain", "Forest"].into_iter().find(|t| *t == land)
}

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    chosen_land_type(game, cx.source).is_some()
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller == cx.controller
        && game.has_type(id, CardType::Land)
}

fn chosen_type(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<String> {
    chosen_land_type(game, cx.source).map(|t| vec![t.to_string()]).unwrap_or_default()
}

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
