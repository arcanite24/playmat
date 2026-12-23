//! Baba Lysaga, Night Witch: "{T}, Sacrifice up to three permanents: If there were three or more card types among
//! the sacrificed permanents, each opponent loses 3 life, you gain 3 life, and you draw three cards."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("BabaLysagaNightWitch.BabaLysagaNightWitchSacrificeCost", can_pay, pay),
    Handler::effect("BabaLysagaNightWitch.BabaLysagaNightWitchEffect", apply),
];

const WATCH_KEY: &str = "BabaLysagaNightWitch.types";

/// Always payable since you may sacrifice 0 permanents.
fn can_pay(_game: &Game, _cx: &PayCostCx) -> bool {
    true
}

/// Sacrifices 0 to 3 permanents you control and records how many distinct card types they had.
fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == cx.seat)
        .collect();
    let chosen = if perms.is_empty() {
        Vec::new()
    } else {
        choose_cards(game, d, cx.seat, &perms, &perms, 0, 3, "permanents to sacrifice")?
    };
    let mut types: Vec<CardType> = Vec::new();
    for &o in &chosen {
        if game.obj(o).zone == Zone::Battlefield {
            for t in [
                CardType::Artifact,
                CardType::Battle,
                CardType::Creature,
                CardType::Enchantment,
                CardType::Instant,
                CardType::Kindred,
                CardType::Land,
                CardType::Planeswalker,
                CardType::Sorcery,
            ] {
                if game.has_type(o, t) && !types.contains(&t) {
                    types.push(t);
                }
            }
        }
    }
    for o in chosen {
        if game.obj(o).zone == Zone::Battlefield && game.obj(o).controller == cx.seat {
            sacrifice(game, o);
        }
    }
    game.set_game_watch(WATCH_KEY, cx.source, types.len() as i32);
    Some(true)
}

/// If three or more card types were among the sacrificed permanents, each opponent loses 3 life, you gain 3 life,
/// and you draw three cards.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let count = game.get_game_watch(WATCH_KEY, cx.source_id());
    game.set_game_watch(WATCH_KEY, cx.source_id(), 0);
    if count < 3 {
        return Some(());
    }
    let you = cx.controller();
    for seat in 0..game.seats() {
        if seat != you && !game.player(seat).lost {
            lose_life(game, seat, 3);
        }
    }
    gain_life(game, you, 3);
    draw(game, you, 3);
    Some(())
}
