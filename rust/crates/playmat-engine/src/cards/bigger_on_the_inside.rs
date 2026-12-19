//! Bigger on the Inside: "Enchanted permanent has '{T}: Target player adds two mana of any one color. The next spell
//! they cast this turn has cascade.'"

use super::*;
use crate::card::{Color, Filter};

pub const HANDLERS: &[Handler] = &[Handler::effect("BiggerOnTheInside.BiggerOnTheInsideEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Grants cascade to the next spell the target player casts this turn, then adds two mana of a color chosen by the
/// ability's controller to that player's mana pool.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    game.next_spell_grants.push((
        target_player,
        cx.source_id(),
        AbilityDef::CascadeAbility { rule: String::new() },
        Filter::of(Vec::new()),
    ));
    let choices: Vec<String> = NAMES.iter().map(|n| (*n).to_string()).collect();
    let q = Query::Choice { message: "Select a color of mana to add 2 of it".into(), choices };
    let color = loop {
        match ask(game, d, cx.controller(), &q) {
            Answer::Text(t) => {
                if let Some(i) = NAMES.iter().position(|n| *n == t) {
                    break Color::ALL[i];
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    game.player_mut(target_player).mana_pool.colored[color.index()] += 2;
    Some(())
}
