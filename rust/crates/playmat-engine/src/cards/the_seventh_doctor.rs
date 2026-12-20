//! The Seventh Doctor: "Whenever The Seventh Doctor attacks, choose a card in your hand. Defending player guesses
//! whether that card's mana value is greater than the number of artifacts you control. If they guessed wrong, you may
//! cast it without paying its mana cost. If you don't cast a spell this way, investigate."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheSeventhDoctor.TheSeventhDoctorEffect", apply).effects(&["new InvestigateEffect()"]),
];

/// Chooses a card from hand and asks the defending player to guess whether its mana value exceeds the number of
/// artifacts the controller controls; on a wrong guess offers to cast it for free, otherwise investigates.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        cx.run(game, d, cx.effects);
        return if d.stopped() { None } else { Some(()) };
    }
    let rule = item_rule(game, cx.item);
    let picked = choose_cards(game, d, you, &hand, &hand, 1, 1, &rule)?.first().copied();
    if log::kept(game) {
        log::inform(game, format!("{} has chosen a card in their hand", log::player(you)));
    }
    let Some(defender) = cx.player(0) else {
        cx.run(game, d, cx.effects);
        return if d.stopped() { None } else { Some(()) };
    };
    let Some(card) = picked else {
        cx.run(game, d, cx.effects);
        return if d.stopped() { None } else { Some(()) };
    };
    let count = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == you && game.has_type(id, CardType::Artifact))
        .count() as i32;
    let msg = format!(
        "Is the chosen card's mana value greater than the number of artifacts {} controls?",
        log::player(you)
    );
    let guessed_greater = choose_use(game, d, defender, &msg)?;
    if log::kept(game) {
        let neg = if guessed_greater { "" } else { "not " };
        log::inform(
            game,
            format!(
                "{} has guessed that the chosen card's mana value is {neg}greater than the number of artifacts controlled by {}",
                log::player(defender),
                log::player(you)
            ),
        );
    }
    let actual_greater = game.obj(card).def.mana_value() as i32 > count;
    let cast = if actual_greater != guessed_greater && !game.has_type(card, CardType::Land) {
        let msg = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
        if choose_use(game, d, you, &msg)? {
            let c = cast_free(game, d, you, card);
            if d.stopped() {
                return None;
            }
            c
        } else {
            false
        }
    } else {
        false
    };
    if !cast {
        cx.run(game, d, cx.effects);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
