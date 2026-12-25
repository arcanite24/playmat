//! Kylox, Visionary Inventor: "Whenever Kylox, Visionary Inventor attacks, sacrifice any number of other creatures,
//! then exile the top X cards of your library, where X is their total power. You may cast any number of instant and/or
//! sorcery spells from among the exiled cards without paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("KyloxVisionaryInventor.KyloxVisionaryInventorEffect", apply)];

fn is_instant_or_sorcery(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    o.is(CardType::Instant) || o.is(CardType::Sorcery)
}

/// Chooses any number of other creatures you control to sacrifice, sums their powers before sacrificing, sacrifices
/// them, exiles the top X cards of your library, then lets you cast any number of instant and/or sorcery spells from
/// among those exiled cards without paying their mana costs (`CardUtil.castMultipleWithAttributeForFree`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            o != src
                && !game.obj(o).phased_out
                && game.obj(o).controller == you
                && game.has_type(o, CardType::Creature)
        })
        .collect();
    let chosen = choose_cards(game, d, you, &others, &others, 0, usize::MAX, "sacrifice")?;
    let x_value: i32 = chosen
        .iter()
        .filter(|&&p| game.obj(p).zone == Zone::Battlefield)
        .map(|&p| game.power_toughness(p).0)
        .sum();
    for p in chosen {
        sacrifice(game, p);
    }
    let take = x_value.max(0) as usize;
    let cards: Vec<ObjId> = game.player(you).library.iter().take(take).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    for &c in &cards {
        game.move_to(c, Zone::Exile);
    }
    let cards: Vec<ObjId> = cards.into_iter().filter(|&c| game.obj(c).zone == Zone::Exile).collect();
    cast_multiple_instant_or_sorcery_for_free(game, d, cx, you, cards)
}

/// Mirrors `etali_primal_storm::cast_multiple_for_free`, restricted to `StaticFilters.FILTER_CARD_INSTANT_OR_SORCERY`.
fn cast_multiple_instant_or_sorcery_for_free(
    game: &mut Game,
    d: &mut dyn Decider,
    cx: &EffectCx,
    you: Seat,
    mut cards: Vec<ObjId>,
) -> Option<()> {
    let max = cards.len();
    let mut cast_count = 0;
    cards.retain(|&c| game.obj(c).zone != Zone::Stack);
    let castable = |game: &Game, cards: &[ObjId]| -> Vec<ObjId> {
        cards.iter().copied().filter(|&c| is_instant_or_sorcery(game, c)).collect()
    };
    if castable(game, &cards).is_empty() {
        return Some(());
    }
    loop {
        let options = castable(game, &cards);
        let card = match options.len() {
            0 => None,
            1 => Some(options[0]),
            _ => {
                let rule = item_rule(game, cx.item);
                choose_cards(game, d, you, &options, &options, 0, 1, &rule)?.first().copied()
            }
        };
        let mut cast = false;
        if let Some(card) = card {
            let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
            if choose_use(game, d, you, &message)? {
                cast = cast_free(game, d, you, card);
                if d.stopped() {
                    return None;
                }
            }
        }
        cards.retain(|&c| game.obj(c).zone != Zone::Stack);
        if cards.is_empty() || castable(game, &cards).is_empty() {
            break;
        }
        if cast {
            cast_count += 1;
            if cast_count >= max {
                break;
            }
        } else {
            let message = format!("You can cast {} more spells for free. Continue casting?", max - cast_count);
            if !choose_use(game, d, you, &message)? {
                break;
            }
        }
    }
    Some(())
}
