//! Forgotten Lore: "Target opponent chooses a card in your graveyard. You may pay {G}. If you do, repeat this
//! process except that opponent can't choose a card already chosen for Forgotten Lore. Then put the last chosen card
//! into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ForgottenLore.ForgottenLoreEffect", apply)];

/// Repeatedly lets the target opponent choose a previously unchosen card in the controller's graveyard while the
/// controller pays {G}, then moves the last chosen card into the controller's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let cost = ManaCost::parse("{G}").ok()?;
    let mut excluded: Vec<ObjId> = Vec::new();
    let mut last: Option<ObjId> = None;
    loop {
        let candidates: Vec<ObjId> = game
            .player(you)
            .graveyard
            .iter()
            .copied()
            .filter(|c| !excluded.contains(c))
            .collect();
        if candidates.is_empty() {
            break;
        }
        let chosen = choose_cards(game, d, opp, &candidates, &candidates, 1, 1, "choose a card in graveyard")?;
        if let Some(&card) = chosen.first() {
            last = Some(card);
            excluded.push(card);
            if log::kept(game) {
                let line = format!(
                    "Forgotten Lore: {} has chosen {}",
                    log::player(opp),
                    log::object(game, card)
                );
                log::inform(game, line);
            }
        }
        let paid = choose_use(game, d, you, "Pay {G} to choose a different card ?")?
            && pay_mana(game, d, you, &cost);
        if d.stopped() {
            return None;
        }
        if !paid {
            break;
        }
    }
    if let Some(card) = last {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
