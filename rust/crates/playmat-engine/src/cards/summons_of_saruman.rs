//! Summons of Saruman: "Amass Orcs X. Mill X cards. You may cast an instant or sorcery spell with mana value X or
//! less from among them without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SummonsOfSaruman.SummonsOfSarumanEffect", apply)];

/// Mills X cards; if X >= 1, lets the controller cast one instant or sorcery card with mana value X or less milled
/// into their graveyard this way without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x;
    if x < 1 {
        return Some(());
    }
    let top: Vec<ObjId> = game.player(you).library.iter().take(x as usize).copied().collect();
    note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    for c in &top {
        game.move_to(*c, Zone::Graveyard);
    }
    let castable: Vec<ObjId> = top
        .into_iter()
        .filter(|&c| {
            let o = game.obj(c);
            o.zone == Zone::Graveyard
                && (o.is(CardType::Instant) || o.is(CardType::Sorcery))
                && o.def.mana_value() as i32 <= x
        })
        .collect();
    let card = match castable.len() {
        0 => return Some(()),
        1 => castable[0],
        _ => {
            let rule = item_rule(game, cx.item);
            let Some(c) = choose_cards(game, d, you, &castable, &castable, 0, 1, &rule)?.first().copied() else {
                return Some(());
            };
            c
        }
    };
    let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
    if choose_use(game, d, you, &message)? {
        cast_free(game, d, you, card);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
