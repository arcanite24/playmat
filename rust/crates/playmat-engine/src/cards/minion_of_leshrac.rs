//! Minion of Leshrac: "Protection from black. At the beginning of your upkeep, Minion of Leshrac deals 5 damage to
//! you unless you sacrifice a creature other than Minion of Leshrac. If Minion of Leshrac deals damage to you this
//! way, tap it. {T}: Destroy target creature or land."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MinionOfLeshrac.MinionLeshracEffect", apply)];

/// Offers to sacrifice another creature you control; if you do not, deals 5 damage to you and taps this permanent
/// if damage was dealt.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| p != src && game.obj(p).controller == you && game.has_type(p, CardType::Creature))
        .collect();
    if choose_use(game, d, you, "Sacrifice another creature to prevent the damage?")? && !candidates.is_empty() {
        let chosen = choose_cards_with(game, d, you, &candidates, &candidates, 1, 1, "sacrifice", true)?;
        if let Some(c) = chosen.first().copied() {
            if game.obj(c).zone == Zone::Battlefield {
                sacrifice(game, c);
                return Some(());
            }
        }
    }
    let dealt = deal_damage(game, src, Target::Player(you), 5, false);
    if dealt > 0 && cx.source_on_battlefield(game) {
        tap(game, src);
    }
    Some(())
}
