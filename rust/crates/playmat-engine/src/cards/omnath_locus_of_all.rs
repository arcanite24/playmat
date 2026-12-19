//! Omnath, Locus of All:
//! "If you would lose unspent mana, that mana becomes black instead.
//! At the beginning of your first main phase, look at the top card of your library. You may reveal that card if it has
//! three or more colored mana symbols in its mana cost. If you do, add three mana in any combination of its colors and
//! put it into your hand. If you don't reveal it, put it into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("OmnathLocusOfAll.OmnathLocusOfAllManaEffect", Rule::ManaBecomes(black)),
    Handler::effect("OmnathLocusOfAll.OmnathLocusOfAllCardEffect", look_and_reveal),
];

/// Its controller's unspent mana becomes black (`setManaBecomesBlack`).
fn black(_: &Game, cx: &StaticCx, seat: Seat) -> Option<usize> {
    (seat == cx.controller).then_some(Color::B.index())
}

/// Looks at the top card of your library. If it has three or more colored mana symbols in its mana cost, you may reveal
/// it to add three mana in any combination of its colors. Then puts that card into your hand.
fn look_and_reveal(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    game.looked_at.push(crate::state::LookedAt { viewer: you, source: src, zcc, bare: false, cards: vec![card] });
    let cost = &game.obj(card).def.cost;
    let colored_symbols = cost.colored.iter().sum::<u32>() as usize + cost.hybrid.len() + cost.mono.len();
    if colored_symbols >= 3 {
        let msg = format!("Reveal {}?", log::object(game, card));
        if choose_use(game, d, you, &msg)? {
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc,
                paren: false,
                cards: vec![(card, Zone::Library)],
            });
            let colors: Vec<Color> =
                Color::ALL.into_iter().filter(|c| game.obj(card).def.colors.contains(c)).collect();
            if !colors.is_empty() {
                let mut defaults = vec![0; colors.len()];
                defaults[0] = 3;
                let ranges = vec![(0, 3); colors.len()];
                let values = multi_amount(game, d, you, defaults, ranges, (3, 3), (None, Vec::new()))?;
                let mut mana = Mana::default();
                for (c, v) in colors.iter().zip(values) {
                    mana.colored[c.index()] += v.max(0) as u32;
                }
                game.player_mut(you).add_pool_mana(mana, false, false);
            }
        }
    }
    if game.obj(card).zone == Zone::Library {
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
