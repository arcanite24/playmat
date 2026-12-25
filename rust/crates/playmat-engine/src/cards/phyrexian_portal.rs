//! Phyrexian Portal: "{3}: If your library has ten or more cards in it, target opponent looks at the top ten cards
//! of your library and separates them into two face-down piles. Exile one of those piles. Search the other pile for
//! a card, put it into your hand, then shuffle the rest of that pile into your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PhyrexianPortal.PhyrexianPortalEffect", apply)];

/// Splits the top ten cards into two piles, exiles the unchosen pile, puts one card from the chosen pile into hand,
/// and shuffles the controller's library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    if game.player(you).library.len() < 10 {
        return Some(());
    }
    let cards: Vec<ObjId> = game.player(you).library.iter().take(10).copied().collect();
    let pile1 = choose_cards(game, d, opponent, &cards, &cards, 0, cards.len(), "cards to put in the first pile")?;
    let pile2: Vec<ObjId> = cards.into_iter().filter(|c| !pile1.contains(c)).collect();
    if log::kept(game) {
        log::inform(
            game,
            format!(
                "{} separated the top 10 cards of {}'s library into two face-down piles ({} cards and {} cards)",
                log::player(opponent),
                log::player(you),
                pile1.len(),
                pile2.len()
            ),
        );
    }
    let choice = ask_choice_bool(
        game,
        d,
        you,
        "Choose pile to search for a card (the other will be exiled):".into(),
        format!("Pile 1 ({} cards)", pile1.len()),
        format!("Pile 2 ({} cards)", pile2.len()),
    )?;
    if log::kept(game) {
        log::inform(
            game,
            format!("{} chooses to search the {} pile", log::player(you), if choice { "first" } else { "second" }),
        );
    }
    let (chosen_pile, exile_pile) = if choice { (pile1, pile2) } else { (pile2, pile1) };
    for c in exile_pile {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Exile);
        }
    }
    if !chosen_pile.is_empty() {
        // Java uses `new TargetCard(Zone.HAND, ...)` against cards in `Zone.LIBRARY`, so
        // `possibleTargets` is empty; `HumanPlayer.choose` still prompts once with no
        // selectable targets and exits on Done without moving a card to hand.
        let _ = choose_cards(game, d, you, &chosen_pile, &[], 1, 1, "card to put into your hand")?;
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
