//! Arcane Endeavor: "Roll two d8 and choose one result. Draw cards equal to that result. Then you may cast an instant
//! or sorcery spell with mana value less than or equal to the other result from your hand without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArcaneEndeavor.ArcaneEndeavorEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let first_result = roll_die(game, you, 8, src);
    let second_result = roll_die(game, you, 8, src);
    let (draw_n, max_mv) = if first_result != second_result {
        let msg = format!(
            "Choose a number of cards to draw (Yes: {first_result}, No: {second_result}). The other number will be the maximum mana value of the spell you cast."
        );
        if choose_use(game, d, you, &msg)? {
            (first_result, second_result)
        } else {
            (second_result, first_result)
        }
    } else {
        (second_result, first_result)
    };
    if draw_n > 0 {
        draw(game, you, draw_n as usize);
    }
    let candidates: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|&c| {
            let def = &game.obj(c).def;
            (def.is(CardType::Instant) || def.is(CardType::Sorcery)) && def.mana_value() as i32 <= max_mv
        })
        .collect();
    let card = match candidates.len() {
        0 => None,
        1 => Some(candidates[0]),
        _ => choose_cards(game, d, you, &candidates, &candidates, 0, 1, "card to cast")?.first().copied(),
    };
    if let Some(card) = card {
        let msg = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
        if choose_use(game, d, you, &msg)? {
            cast_free(game, d, you, card);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
