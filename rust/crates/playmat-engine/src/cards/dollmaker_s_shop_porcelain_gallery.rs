//! Dollmaker's Shop // Porcelain Gallery:
//! `SetBasePowerToughnessAllEffect(DynamicValue, Duration.WhileOnBattlefield, FilterPermanent)`:
//! "Creatures you control have base power and toughness each equal to the number of creatures you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous("SetBasePowerToughnessAllEffect", applies, Layer::SetPt(pt))
    .args(&["amount", "while_on_battlefield", "filter"])];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.matches(game, 0, id)
}

fn pt(game: &Game, cx: &StaticCx, _: ObjId) -> (i32, i32) {
    let Some(raw) = cx.args.first() else { return (0, 0) };
    let Ok(amount) = serde_json::from_str::<crate::card::Amount>(raw) else { return (0, 0) };
    let n = game.value(&amount, cx.controller, cx.source, 0);
    (n, n)
}
