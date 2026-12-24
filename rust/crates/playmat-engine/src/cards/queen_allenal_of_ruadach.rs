//! Queen Allenal of Ruadach: "Queen Allenal of Ruadach's power and toughness are each equal to the number of creatures
//! you control. If one or more creature tokens would be created under your control, those tokens plus a 1/1 white
//! Soldier creature token are created instead."

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "QueenAllenalOfRuadach.QueenAllenalOfRuadachEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)];

/// Matches when the controller is creating one or more creature tokens.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
        && ev.amount > 0
        && (ev.combat || ev.token.as_ref().is_some_and(|t| t.types.contains(&CardType::Creature)))
}

/// Also creates a 1/1 white Soldier creature token alongside the event's tokens.
fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let soldier = TokenDef {
        name: "Soldier Token".into(),
        class: "SoldierToken".into(),
        types: vec![CardType::Creature],
        colors: vec![Color::W],
        subtypes: vec!["Soldier".into()],
        supertypes: Vec::new(),
        power: 1,
        toughness: 1,
        abilities: Vec::new(),
        all_creature_types: false,
        loyalty: None,
        images: std::collections::BTreeMap::new(),
        back: None,
        cost: String::new(),
    };
    let def = Arc::new(soldier.card());
    let id = game.create_obj(def, cx.controller, Zone::Library);
    let o = game.obj_mut(id);
    o.token = true;
    o.trigger_order = (1 << 32) + id.0 as u64;
    enter_battlefield(game, d, id, cx.controller, false);
    if d.stopped() {
        return None;
    }
    Some(false)
}
