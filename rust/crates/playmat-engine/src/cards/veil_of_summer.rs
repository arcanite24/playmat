//! Veil of Summer: "Draw a card if an opponent has cast a blue or black spell this turn. Spells you control can't be
//! countered this turn. You and permanents you control gain hexproof from blue and from black until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("VeilOfSummer.VeilOfSummerCondition", opponent_cast_ub),
    Handler::effect("VeilOfSummer.VeilOfSummerEffect", grant_hexproof).effects(&[
        "new GainAbilityControlledEffect(HexproofFromBlueAbility.getInstance(), Duration.EndOfTurn, StaticFilters.FILTER_PERMANENTS)",
        "new GainAbilityControlledEffect(HexproofFromBlackAbility.getInstance(), Duration.EndOfTurn, StaticFilters.FILTER_PERMANENTS)",
        "new GainAbilityControllerEffect(HexproofFromBlueAbility.getInstance(), Duration.EndOfTurn)",
        "new GainAbilityControllerEffect(HexproofFromBlackAbility.getInstance(), Duration.EndOfTurn)",
    ]),
];

fn opponent_cast_ub(game: &Game, you: Seat, _src: ObjId) -> bool {
    game.watch.spells.iter().any(|s| {
        if s.caster == you {
            return false;
        }
        let c = game.colors(s.card);
        c.contains(&Color::U) || c.contains(&Color::B)
    })
}

fn grant_hexproof(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    cx.run(game, d, cx.effects);
    if d.stopped() {
        return None;
    }
    Some(())
}
