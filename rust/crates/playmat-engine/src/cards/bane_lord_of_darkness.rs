//! Bane, Lord of Darkness:
//! "As long as your life total is less than or equal to half your starting life total, Bane, Lord of Darkness has
//! indestructible."
//! "Whenever another nontoken creature you control dies, target opponent may have you draw a card. If they don't,
//! you may put a creature card with equal or lesser toughness from your hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("BaneLordOfDarkness.BaneLordOfDarknessCondition", half_life_or_less),
    Handler::effect("BaneLordOfDarkness.BaneLordOfDarknessEffect", apply),
];

/// Your life total is less than or equal to half your starting life total.
fn half_life_or_less(game: &Game, you: Seat, _source: ObjId) -> bool {
    2 * game.player(you).life <= game.starting_life
}

/// Target opponent may have you draw a card; otherwise you may put a creature card with equal or lesser toughness
/// from your hand onto the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let prompt = format!("Have {} draw a card or put a creature into play?", log::player(you));
    let prev_buttons = game.yes_no_buttons.replace(("Draw card".into(), "Play creature".into()));
    let draw = choose_use(game, d, opp, &prompt);
    game.yes_no_buttons = prev_buttons;
    let draw = draw?;
    if draw {
        draw_one(game, you, &[]);
        return Some(());
    }
    let Some((died, _)) = cx.item.died else {
        return Some(());
    };
    let toughness = game.obj(died).toughness_lki.unwrap_or_else(|| game.power_toughness(died).1);
    let can: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|&c| {
            game.has_type(c, CardType::Creature) && game.power_toughness(c).1 <= toughness
        })
        .collect();
    if can.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &can, &can, 0, 1, "creature card with equal or lesser toughness")?;
    for c in chosen {
        if game.obj(c).zone == Zone::Hand {
            put_onto_battlefield(game, d, c, you);
        }
    }
    Some(())
}
