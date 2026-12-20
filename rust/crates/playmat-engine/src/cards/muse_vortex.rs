//! Muse Vortex: "Exile the top X cards of your library. You may cast an instant or sorcery spell with mana value X or
//! less from among them without paying its mana cost. Then put the exiled instant and sorcery cards that weren't cast
//! this way into your hand and the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MuseVortex.MuseVortexEffect", apply)];

/// Exiles the top X cards of the controller's library, lets them cast one instant or sorcery with mana value X or less
/// for free, moves the remaining exiled instants and sorceries to hand, and puts the rest on the bottom randomly.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x;
    if x < 1 {
        return Some(());
    }
    let cards: Vec<ObjId> = game.player(you).library.iter().take(x as usize).copied().collect();
    for &c in &cards {
        game.move_to(c, Zone::Exile);
    }
    let exiled: Vec<ObjId> = cards.into_iter().filter(|&c| game.obj(c).zone == Zone::Exile).collect();
    let castable: Vec<ObjId> = exiled
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            (o.is(CardType::Instant) || o.is(CardType::Sorcery)) && o.def.mana_value() <= x as u32
        })
        .collect();
    if !castable.is_empty() {
        let pick = match castable.len() {
            1 => Some(castable[0]),
            _ => {
                let rule = item_rule(game, cx.item);
                choose_cards(game, d, you, &castable, &castable, 0, 1, &rule)?.first().copied()
            }
        };
        if let Some(card) = pick {
            let msg = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
            if choose_use(game, d, you, &msg)? {
                cast_free(game, d, you, card);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    for &c in &exiled {
        let o = game.obj(c);
        if o.zone == Zone::Exile && (o.is(CardType::Instant) || o.is(CardType::Sorcery)) {
            game.move_to(c, Zone::Hand);
        }
    }
    let rest: Vec<ObjId> = exiled.into_iter().filter(|&c| game.obj(c).zone == Zone::Exile).collect();
    if !put_cards(game, d, you, &rest, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
