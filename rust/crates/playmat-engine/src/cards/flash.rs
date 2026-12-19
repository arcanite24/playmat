//! Flash: "You may put a creature card from your hand onto the battlefield. If you do, sacrifice it unless you pay its
//! mana cost reduced by up to {2}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Flash.FlashEffect", apply)];

/// Formats a `ManaCost` into XMage's brace-symbol text (e.g. `{2}{U}{U}`, or `{0}` when empty).
fn format_mana_cost(cost: &ManaCost) -> String {
    let mut out = String::new();
    if cost.generic > 0 {
        out.push_str(&format!("{{{}}}", cost.generic));
    }
    for _ in 0..cost.colorless {
        out.push_str("{C}");
    }
    for _ in 0..cost.snow {
        out.push_str("{S}");
    }
    const LETTERS: [&str; 5] = ["W", "U", "B", "R", "G"];
    for (k, letter) in LETTERS.iter().enumerate() {
        let phy = cost.phyrexian[k];
        let normal = cost.colored[k].saturating_sub(phy);
        for _ in 0..normal {
            out.push_str(&format!("{{{}}}", letter));
        }
        for _ in 0..phy {
            out.push_str(&format!("{{{}/P}}", letter));
        }
    }
    for &(a, b) in &cost.hybrid {
        out.push_str(&format!("{{{}/{}}}", LETTERS[a], LETTERS[b]));
    }
    for &(a, b) in &cost.hybrid_phyrexian {
        out.push_str(&format!("{{{}/{}/P}}", LETTERS[a], LETTERS[b]));
    }
    for &m in &cost.mono {
        out.push_str(&format!("{{2/{}}}", LETTERS[m]));
    }
    if out.is_empty() {
        "{0}".into()
    } else {
        out
    }
}

/// Optionally puts a creature card from hand onto the battlefield, then sacrifices it unless the controller pays its
/// mana cost reduced by up to {2}.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    if !choose_use(game, d, controller, "Put a creature card from your hand onto the battlefield?")? {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .player(controller)
        .hand
        .iter()
        .copied()
        .filter(|&c| game.obj(c).def.is(CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, controller, &creatures, &creatures, 1, 1, &item_rule(game, cx.item))?;
    let Some(card) = chosen.first().copied() else {
        return Some(());
    };
    let mut reduced = game.obj(card).def.cost.clone();
    reduced.x = 0;
    reduced.generic = reduced.generic.saturating_sub(2);
    reduced.text = format_mana_cost(&reduced);
    enter_battlefield(game, d, card, controller, false);
    if d.stopped() {
        return None;
    }
    let bf_zcc = game.obj(card).zcc;
    let prompt = format!("Pay {}?", reduced.text);
    if choose_use(game, d, controller, &prompt)? {
        if pay_mana(game, d, controller, &reduced) {
            return Some(());
        }
        if d.stopped() {
            return None;
        }
    }
    if game.obj(card).zone == Zone::Battlefield && game.obj(card).zcc == bf_zcc {
        sacrifice(game, card);
    }
    Some(())
}
