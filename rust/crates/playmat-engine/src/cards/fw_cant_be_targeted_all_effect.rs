//! `CantBeTargetedAllEffect(filterTarget, filterSource, Duration.WhileOnBattlefield)`:
//! permanents matching `filterTarget` can't be the targets of spells (or spells and abilities) matching `filterSource`.
//! (Dense Foliage, Spellbane Centaur)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "CantBeTargetedAllEffect",
    Rule::CantBeTargeted(cant_target),
)
.args(&["filter", "filter", "while_on_battlefield"])];

/// Whether `src` is an ability rather than a spell (matching `shanna_sisays_legacy.rs`).
fn is_ability(game: &Game, src: ObjId) -> bool {
    let zone = game.obj(src).zone;
    let spell = zone == Zone::Stack && game.stack.iter().any(|i| i.card == src && i.ability.is_none());
    !spell
        && (matches!(zone, Zone::Battlefield | Zone::Command)
            || game.stack.iter().any(|i| i.card == src && i.ability.is_some()))
}

fn cant_target(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, src: ObjId) -> bool {
    if !cx.matches(game, 0, id) {
        return false;
    }
    let only_spells = cx.args.get(1).is_some_and(|a| a.contains("FilterSpell"));
    if only_spells && is_ability(game, src) {
        return false;
    }
    cx.matches(game, 1, src)
}
