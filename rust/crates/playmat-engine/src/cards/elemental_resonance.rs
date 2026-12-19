//! Elemental Resonance: "At the beginning of your first main phase, add mana equal to enchanted permanent's mana
//! cost."

use super::*;
use crate::card::{Mana, ManaCost};

pub const HANDLERS: &[Handler] = &[Handler::effect("ElementalResonance.ElementalResonanceEffect", apply)];

/// Formats a `Mana` pool value using XMage brace notation (generic/colorless first, then WUBRG).
fn format_mana(m: &Mana) -> String {
    let mut s = String::new();
    if m.colorless > 0 {
        s.push_str(&format!("{{{}}}", m.colorless));
    }
    const SYMBOLS: [&str; 5] = ["W", "U", "B", "R", "G"];
    for (i, sym) in SYMBOLS.iter().enumerate() {
        for _ in 0..m.colored[i] {
            s.push('{');
            s.push_str(sym);
            s.push('}');
        }
    }
    s
}

/// Expands a `ManaCost` into distinct `Mana` combinations matching XMage's `ManaCost.getOptions()`.
fn mana_options(cost: &ManaCost) -> Vec<(String, Mana)> {
    if cost.unpayable {
        return Vec::new();
    }
    let mut current = vec![Mana {
        colored: cost.colored,
        colorless: cost.generic + cost.colorless + cost.snow,
    }];
    // Subtract phyrexian symbols from colored first, then branch on paying color vs paying 0 mana (2 life).
    for (i, &phy) in cost.phyrexian.iter().enumerate() {
        for _ in 0..phy {
            let mut next = Vec::with_capacity(current.len() * 2);
            for m in &current {
                let mut without = *m;
                without.colored[i] = without.colored[i].saturating_sub(1);
                next.push(*m);
                next.push(without);
            }
            current = next;
        }
    }
    // Hybrid symbols (including hybrid phyrexian, which already appear in `hybrid`).
    let mut hyb_phy_left = cost.hybrid_phyrexian.clone();
    for &(a, b) in &cost.hybrid {
        let is_phy = if let Some(pos) = hyb_phy_left.iter().position(|&p| p == (a, b)) {
            hyb_phy_left.remove(pos);
            true
        } else {
            false
        };
        let mut next = Vec::with_capacity(current.len() * if is_phy { 3 } else { 2 });
        for m in &current {
            let mut ma = *m;
            ma.colored[a] += 1;
            next.push(ma);
            let mut mb = *m;
            mb.colored[b] += 1;
            next.push(mb);
            if is_phy {
                next.push(*m);
            }
        }
        current = next;
    }
    // Monocolored hybrid symbols ({2/C}).
    for &c in &cost.mono {
        let mut next = Vec::with_capacity(current.len() * 2);
        for m in &current {
            let mut mc = *m;
            mc.colored[c] += 1;
            next.push(mc);
            let mut mg = *m;
            mg.colorless += 2;
            next.push(mg);
        }
        current = next;
    }
    let mut out: Vec<(String, Mana)> = Vec::new();
    for m in current {
        let label = format_mana(&m);
        if !label.is_empty() && !out.iter().any(|(existing, _)| existing == &label) {
            out.push((label, m));
        }
    }
    out
}

/// Adds mana equal to the enchanted permanent's mana cost, prompting when there are multiple combinations.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let o = game.obj(src);
    let attached = if o.zone == Zone::Battlefield { o.attached_to } else { o.lki_attached_to };
    let Some((perm, _)) = attached else { return Some(()) };
    let cost = game.obj(perm).def.cost.clone();
    let options = mana_options(&cost);
    if options.is_empty() {
        return Some(());
    }
    let you = cx.controller();
    let mana = if options.len() == 1 {
        options[0].1
    } else {
        let choices: Vec<String> = options.iter().map(|(label, _)| label.clone()).collect();
        let q = Query::Choice { message: "Choose a mana combination".into(), choices: choices.clone() };
        loop {
            match ask(game, d, you, &q) {
                Answer::Text(t) => {
                    if let Some(i) = choices.iter().position(|c| *c == t) {
                        break options[i].1;
                    }
                }
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    let snow = game.is_snow(src);
    game.player_mut(you).add_pool_mana(mana, snow, false);
    Some(())
}
