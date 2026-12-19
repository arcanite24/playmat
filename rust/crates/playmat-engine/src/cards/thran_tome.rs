//! Thran Tome: "{5}, {T}: Reveal the top three cards of your library. Target opponent chooses one of those cards. Put
//! that card into your graveyard, then draw two cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThranTome.ThranTomeEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let cards: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    if log::kept(game) && !cards.is_empty() {
        let names = cards.iter().map(|c| log::object(game, *c)).collect::<Vec<_>>().join(", ");
        log::inform(
            game,
            format!("{} reveals {names} ({})", log::player(you), log::object(game, cx.source_id())),
        );
    }
    let to_grave = if cards.len() == 1 {
        Some(cards[0])
    } else if cards.is_empty() {
        None
    } else {
        let rule = item_rule(game, cx.item);
        let picked = choose_cards(game, d, opp, &cards, &cards, 1, 1, &rule)?;
        picked.first().copied()
    };
    if let Some(c) = to_grave {
        game.move_to(c, Zone::Graveyard);
    }
    dredge_or_draw(game, d, you, 2);
    if d.stopped() {
        return None;
    }
    Some(())
}
