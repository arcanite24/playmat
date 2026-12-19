//! Mercadian Lift: "{1}, {T}: Put a winch counter on Mercadian Lift. {T}, Remove X winch counters from Mercadian Lift:
//! You may put a creature card with mana value X from your hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MercadianLift.MercadianLiftEffect", apply)];

/// Optionally puts a creature card with mana value X from the controller's hand onto the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x;
    let eligible: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|&c| game.obj(c).def.is(CardType::Creature) && game.obj(c).def.mana_value() as i32 == x)
        .collect();
    if eligible.is_empty() {
        return Some(());
    }
    let msg = format!("Put a creature card with mana value {x} from your hand onto the battlefield?");
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let prompt = format!("creature card with mana value {x}");
    let chosen = choose_cards(game, d, you, &eligible, &eligible, 1, 1, &prompt)?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Hand {
            put_onto_battlefield(game, d, card, you);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
