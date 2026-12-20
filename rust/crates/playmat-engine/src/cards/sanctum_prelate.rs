//! Sanctum Prelate: "As Sanctum Prelate enters, choose a number. Noncreature spells with mana value equal to the
//! chosen number can't be cast."

use super::*;

const KEY_PREFIX: &str = "__sanctum_prelate_num:";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SanctumPrelate.ChooseNumberEffect", choose_number),
    Handler::rule("SanctumPrelate.SanctumPrelateReplacementEffect", Rule::CantCastOnStack(cant_cast)),
];

fn chosen_number(game: &Game, src: ObjId) -> Option<i32> {
    game.names_chosen
        .iter()
        .rev()
        .find_map(|(o, s)| (*o == src).then(|| s.strip_prefix(KEY_PREFIX)?.parse::<i32>().ok()).flatten())
}

fn choose_number(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let q = Query::Amount { min: 0, max: i32::MAX };
    let number_choice = loop {
        match ask(game, d, you, &q) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    game.names_chosen.retain(|(o, s)| !(*o == src && s.starts_with(KEY_PREFIX)));
    game.names_chosen.push((src, format!("{KEY_PREFIX}{number_choice}")));
    let name = log::object(game, src);
    game.obj_mut(src).add_info("chosen players", &format!("Chosen Number: {number_choice}"));
    log::inform(game, format!("{name}, chosen number: {number_choice}"));
    Some(())
}

fn cant_cast(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, face: &CardDef) -> bool {
    let Some(chosen) = chosen_number(game, cx.source) else { return false };
    if face.is(CardType::Creature) {
        return false;
    }
    let Some(item) = game.stack.iter().rev().find(|i| i.card == id && i.ability.is_none() && i.delayed.is_none()) else {
        return false;
    };
    let mv = face.cost.mana_value() as i32 + item.x * face.cost.x as i32;
    mv == chosen
}
