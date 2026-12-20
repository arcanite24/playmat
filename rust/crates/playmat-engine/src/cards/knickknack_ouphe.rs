//! Knickknack Ouphe: "When Knickknack Ouphe enters, reveal the top X cards of your library. You may put any number of
//! Aura cards with mana value X or less from among them onto the battlefield. Then put all cards revealed this way
//! that weren't put onto the battlefield on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KnickknackOuphe.KnickknackOuphePutOntoBattlefieldEffect", apply)];

/// Reveals the top X cards, lets the controller put any number of Aura cards with mana value X or less onto the
/// battlefield, and puts the remaining revealed cards on the bottom of the library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = cx.item.x;
    if count <= 0 {
        return Some(());
    }
    let src = cx.source_id();
    let src_zcc = game.obj(src).zcc;
    let mut cards: Vec<ObjId> = game.player(you).library.iter().take(count as usize).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc: src_zcc,
        paren: false,
        cards: cards.iter().copied().map(|c| (c, Zone::Library)).collect(),
    });
    let matching: Vec<ObjId> = cards
        .iter()
        .copied()
        .filter(|&c| {
            game.obj(c).def.types.contains(&CardType::Enchantment)
                && game.obj(c).def.has_subtype("Aura")
                && (game.obj(c).def.mana_value() as i32) <= count
        })
        .collect();
    if !matching.is_empty() {
        let prompt = format!("Aura cards with mana value {} or less to put onto the battlefield", count);
        let max = (count as usize).min(matching.len());
        let chosen = choose_cards(game, d, you, &cards, &matching, 0, max, &prompt)?;
        for c in chosen {
            cards.retain(|&id| id != c);
            if game.obj(c).zone == Zone::Library {
                put_onto_battlefield(game, d, c, you);
                if d.stopped() {
                    return None;
                }
            }
        }
    } else if log::kept(game) {
        log::inform(game, format!("No Aura cards with mana value {} or less to choose.", count));
    }
    let mut rest: Vec<ObjId> =
        cards.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !rest.is_empty() {
        if rest.len() > 1 {
            game.rng.shuffle(&mut rest);
        }
        let lib = &mut game.player_mut(you).library;
        for &c in &rest {
            lib.retain(|&id| id != c);
        }
        lib.extend(rest);
    }
    Some(())
}
