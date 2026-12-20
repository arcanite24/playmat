//! Power Leak: "At the beginning of the upkeep of enchanted enchantment's controller, that player may pay any amount
//! of mana. Power Leak deals 2 damage to that player. Prevent X of that damage, where X is the amount of mana that
//! player paid this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PowerLeak.PowerLeakEffect", apply)];

/// Offers the active player to pay X mana to prevent X of the 2 damage Power Leak then deals to them.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = game.active else { return Some(()) };
    let src = cx.source_id();
    let src_name = log::object(game, src);
    let msg = format!("Pay {{X}} to prevent X damage from {src_name}?");
    let mut x_value = 0i32;
    let mut paid = false;
    if choose_use(game, d, player, &msg)? {
        let q = Query::Amount { min: 0, max: i32::MAX };
        x_value = loop {
            match ask(game, d, player, &q) {
                Answer::Int(n) => break n.max(0),
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        let cost = ManaCost { generic: x_value as u32, ..ManaCost::default() };
        paid = pay_mana(game, d, player, &cost);
        if d.stopped() {
            return None;
        }
        if paid {
            log::inform(game, format!("{} paid {{{x_value}}} for {src_name}", log::player(player)));
        } else {
            log::inform(game, format!("{} didn't pay {{X}} for {src_name}", log::player(player)));
        }
    } else {
        log::inform(game, format!("{} didn't pay {{X}} for {src_name}", log::player(player)));
    }
    let shield_idx = if paid && x_value > 0 {
        let i = game.prevent_to_target.len();
        game.prevent_to_target.push((Target::Player(player), 0, x_value, false, src));
        Some(i)
    } else {
        None
    };
    deal_damage(game, src, Target::Player(player), 2, false);
    if let Some(i) = shield_idx {
        if game.prevent_to_target.len() > i {
            game.prevent_to_target.remove(i);
        }
    }
    Some(())
}
