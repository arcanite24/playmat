//! Tsabo's Web: "When Tsabo's Web enters the battlefield, draw a card. Each land with an activated ability that isn't
//! a mana ability doesn't untap during its controller's untap step."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("TsabosWeb.TsabosWebPreventUntapEffect", Rule::CantUntap(applies))];

fn applies(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    game.step == Some(Step::Untap)
        && game.active == Some(o.controller)
        && o.zone == Zone::Battlefield
        && game.has_type(id, CardType::Land)
        && has_non_mana_activated_ability(game, id)
}

fn has_non_mana_activated_ability(game: &Game, id: ObjId) -> bool {
    let is_non_mana = |a: &AbilityDef| {
        a.activated().is_some()
            && !a.from_hand()
            && !a.from_graveyard()
            && !matches!(a, AbilityDef::TurnFaceUpAbility { .. })
    };
    let o = game.obj(id);
    let lost = o.lost_all != 0 || game.abilities_lost_at(id).is_some();
    (!lost && o.def.abilities.iter().any(is_non_mana)) || game.granted_abilities(id).iter().any(is_non_mana)
}
