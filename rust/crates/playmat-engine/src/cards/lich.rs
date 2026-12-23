//! Lich: "If you would gain life, draw that many cards instead. Whenever you're dealt damage, sacrifice that many
//! nontoken permanents. If you can't, you lose the game."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "Lich.LichLifeGainReplacementEffect",
        &[EventType::GainLife],
        applies_gain_life,
        replace_gain_life,
    ),
    Handler::effect("Lich.LichDamageEffect", apply_damage),
];

fn applies_gain_life(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && ev.amount > 0
}

fn replace_gain_life(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    if ev.amount > 0 {
        draw(game, ev.player, ev.amount as usize);
    }
    true
}

fn apply_damage(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = cx.item.x.max(0) as usize;
    if count == 0 {
        return Some(());
    }
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you && !game.obj(o).token)
        .collect();
    if candidates.len() < count {
        if !cant_lose_or_win(game, you, false) {
            game.player_mut(you).lost = true;
        }
        return Some(());
    }
    let chosen = choose_cards_rounds(game, d, you, &candidates, count, count)?;
    for p in chosen {
        if game.obj(p).zone == Zone::Battlefield {
            sacrifice(game, p);
        }
    }
    Some(())
}
