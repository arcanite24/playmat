//! Preferred Selection: "At the beginning of your upkeep, look at the top two cards of your library. You may
//! sacrifice Preferred Selection and pay {2}{G}{G}. If you do, put one of those cards into your hand. If you don't,
//! put one of those cards on the bottom of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PreferredSelection.PreferredSelectionEffect", apply)];

/// Looks at the top two cards of your library, optionally sacrifices this permanent and pays {2}{G}{G} to put one into
/// your hand, or otherwise puts one on the bottom of your library, leaving the rest on top in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let top: Vec<ObjId> = game.player(controller).library.iter().take(2).copied().collect();
    if !top.is_empty() {
        let names: Vec<String> = top.iter().map(|c| log::object(game, *c)).collect();
        log::inform(game, format!("Top two cards: {}", names.join(", ")));
    }
    let mut paid = false;
    if choose_use(game, d, controller, "Sacrifice this permanent and pay {2}{G}{G}?")?
        && cx.source_on_battlefield(game)
    {
        let src = cx.source_id();
        let before = game.clone();
        let before_zcc = game.obj(src).zcc;
        sacrifice(game, src);
        let sac_ok = game.obj(src).zone != Zone::Battlefield || game.obj(src).zcc != before_zcc;
        if sac_ok {
            let cost = ManaCost { generic: 2, colored: [0, 0, 0, 0, 2], ..ManaCost::default() };
            paid = pay_mana(game, d, controller, &cost);
            if d.stopped() {
                return None;
            }
            if !paid {
                *game = before;
            }
        }
    }
    let cards: Vec<ObjId> = game.player(controller).library.iter().take(2).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let rule = if paid { "card to put into your hand" } else { "card to put on the bottom of your library" };
    let chosen = choose_cards(game, d, controller, &cards, &cards, 1, 1, rule)?;
    let picked = chosen.first().copied();
    if let Some(c) = picked {
        if paid {
            game.move_to(c, Zone::Hand);
        } else {
            to_library(game, c, false);
        }
    }
    let rest: Vec<ObjId> = cards.into_iter().filter(|c| Some(*c) != picked).collect();
    if !rest.is_empty() && !put_on_library(game, d, controller, &rest, true, true) {
        return None;
    }
    Some(())
}
