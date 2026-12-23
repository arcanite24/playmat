//! Sunforger:
//! - "{R}{W}, Unattach Sunforger: Search your library for a red or white instant card with mana
//!   value 4 or less and cast that card without paying its mana cost. Then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Sunforger.SunforgerEffect", apply),
    Handler::pay_cost("Sunforger.SunforgerUnattachCost", can_unattach, do_unattach),
];

fn can_unattach(game: &Game, cx: &PayCostCx) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.obj(cx.source).attached_to.is_some()
}

fn do_unattach(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    if game.obj(cx.source).zone != Zone::Battlefield || game.obj(cx.source).attached_to.is_none() {
        return Some(false);
    }
    game.obj_mut(cx.source).attached_to = None;
    Some(true)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let filter = crate::card::Filter(vec![
        crate::card::Pred::Type { t: CardType::Instant },
        crate::card::Pred::Or {
            xs: vec![
                crate::card::Pred::Color { c: crate::card::Color::R },
                crate::card::Pred::Color { c: crate::card::Color::W },
            ],
        },
        crate::card::Pred::Mv { cmp: crate::card::Cmp::FewerThan, n: 5 },
    ]);
    let found = search_library(game, d, you, &filter, 0, 1, src)?;
    if let Some(&card) = found.first() {
        let turn = game.turn;
        let before = game.clone();
        let prev = game.any_time.replace(true);
        {
            let o = game.obj_mut(card);
            o.may_play = Some((you, turn));
            o.play_cost = Some(ManaCost::default());
            o.cast_only = true;
        }
        let ok = cast(game, d, you, card);
        game.any_time.set(prev);
        if d.stopped() {
            return None;
        }
        if !ok {
            *game = before;
        }
    }
    let mut lib = game.player(you).library.clone();
    game.rng.shuffle(&mut lib);
    game.player_mut(you).library = lib;
    Some(())
}
