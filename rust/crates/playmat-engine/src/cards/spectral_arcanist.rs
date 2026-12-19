//! Spectral Arcanist: "Flying. When Spectral Arcanist enters, you may cast an instant or sorcery spell with mana
//! value less than or equal to the number of Spirits you control from a graveyard without paying its mana cost. If
//! that spell would be put into a graveyard, exile it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpectralArcanist.SpectralArcanistCastEffect", apply)];

/// Offers to cast an instant or sorcery card from any graveyard without paying its mana cost, exiling it instead
/// if it would be put into a graveyard. Note: matches XMage's `ComparisonType.FEWER_THAN` check (`mv < spirits`)
/// rather than the printed `<=`.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let spirits = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == you && game.has_subtype(o, "Spirit"))
        .count() as u32;
    let seats = game.seats();
    let mut options: Vec<ObjId> = Vec::new();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        for &c in &game.player(p).graveyard {
            let o = game.obj(c);
            if (o.is(CardType::Instant) || o.is(CardType::Sorcery)) && o.def.mana_value() < spirits {
                options.push(c);
            }
        }
    }
    let card = match options.len() {
        0 => return Some(()),
        1 => options[0],
        _ => {
            let rule = item_rule(game, cx.item);
            match choose_cards(game, d, you, &options, &options, 0, 1, &rule)?.first() {
                Some(&c) => c,
                None => return Some(()),
            }
        }
    };
    let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
    if choose_use(game, d, you, &message)? {
        let cast = cast_free(game, d, you, card);
        if d.stopped() {
            return None;
        }
        if cast {
            game.exile_if_graveyard.push(card);
        }
    }
    Some(())
}
