//! Nadier, Agent of the Duskenel: "When Nadier leaves the battlefield, create a number of 1/1 green Elf Warrior
//! creature tokens equal to its power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "NadierAgentOfTheDuskenel.NadierAgentOfTheDuskenelEffect",
    apply,
)
.tokens(&["ElfWarriorToken"])];

/// Creates 1/1 green Elf Warrior tokens equal to Nadier's last-known power when it left the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let o = game.obj(src);
    let (is_creature, power) = if o.zone == Zone::Battlefield && o.zcc == cx.source.1 {
        (game.has_type(src, CardType::Creature), game.power_toughness(src).0)
    } else {
        let is_c = o.lki_def.as_ref().unwrap_or(&o.def).types.contains(&CardType::Creature);
        (is_c, o.power_lki.unwrap_or(0))
    };
    if !is_creature || power < 1 {
        return Some(());
    }
    if let Some(tok) = cx.tokens.first() {
        cx.create_tokens(game, d, tok, power);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
