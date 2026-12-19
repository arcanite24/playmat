//! Invasion of Arcavios // Invocation of the Founders:
//! Front: "When Invasion of Arcavios enters, search your library, graveyard, and/or outside the game for an instant or
//! sorcery card you own, reveal it, and put it into your hand. If you search your library this way, shuffle."
//! Back: "Whenever you cast an instant or sorcery spell from your hand, you may copy that spell. You may choose new
//! targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("InvasionOfArcavios.InvasionOfArcaviosEffect", search)
        .filters(&["StaticFilters.FILTER_CARD_INSTANT_OR_SORCERY"])
        .effects(&["new SearchLibraryGraveyardPutInHandEffect(StaticFilters.FILTER_CARD_INSTANT_OR_SORCERY, false)"]),
    Handler::effect("InvasionOfArcavios.InvocationOfTheFoundersEffect", copy_cast_spell),
];

/// Offers to look outside the game first (mirroring `WishEffect`'s exact prompt and return value: declining either
/// prompt falls through to `SearchLibraryGraveyardPutInHandEffect`, while accepting the wish prompt ends the effect
/// even if the sideboard has no matching card).
fn search(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if choose_use(game, d, you, "Look outside the game?")? {
        let wish_prompt = "Reveal an instant or sorcery card you own from outside the game and put it into your hand?";
        if choose_use(game, d, you, wish_prompt)? {
            let source = cx.source_id();
            let filter = &cx.filters[0];
            let outside = game.player(you).outside.clone();
            let possible: Vec<ObjId> = outside
                .into_iter()
                .filter(|c| game.filter_matches(filter, you, Some(source), *c))
                .collect();
            if !possible.is_empty() {
                let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, "Wish")?;
                if let Some(&card) = chosen.first() {
                    game.move_to(card, Zone::Hand);
                    let zcc = game.obj(source).zcc;
                    game.revealed.push(crate::state::Revealed {
                        source,
                        zcc,
                        paren: false,
                        cards: vec![(card, Zone::Outside)],
                    });
                }
            }
            return Some(());
        }
    }
    cx.run(game, d, cx.effects);
    if d.stopped() {
        return None;
    }
    Some(())
}

/// Copies the instant or sorcery spell that triggered Invocation of the Founders, offering new targets.
fn copy_cast_spell(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    let Some(original) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).cloned()
    else {
        return Some(());
    };
    copy_spell_with(game, d, &original, cx.controller(), true, false)?;
    Some(())
}
