// The 1.0c league gate uses a 16-bit quotient (panic 0x9232).
// Reference: SWOS United src/career_status.c, default career_params.c.
pub const MAX_GATE: i64 = 65_535;
const TARGET_GATE: i64 = 63_000; // modest headroom, also matches the tested Saluzzo fix
#[derive(Clone, Copy, Debug)]
pub struct Finance {
    pub total: i64,
    pub divisor: i64,
    pub wage_divisor: i64,
    pub weekly_wages: i64,
    pub weekly_running: i64,
}
#[derive(Clone, Copy, Debug)]
pub struct Projection {
    pub wages: i64,
    pub running: i64,
    pub team_value: i64,
}
#[derive(Clone, Debug)]
pub struct WagePlan {
    pub changes: Vec<(usize, i64)>,
    pub projection: Projection,
    pub skipped: usize,
}
pub fn stock_wage(base_k: i64, percent: i64, divisor: i64) -> Option<i64> {
    if !(1..=65_535).contains(&divisor)
        || !(0..=19_000).contains(&base_k)
        || !(0..=100).contains(&percent)
    {
        return None;
    }
    let wage = (base_k * percent / 100 * 1000 / 768 * 96) / divisor;
    // Do not introduce a 16-bit division overflow or wrapped wage.
    (wage <= 65_535).then_some(wage)
}
pub fn stock_running(team_value: i64, divisor: i64) -> Option<i64> {
    if !(1..=65_535).contains(&divisor) || !(0..=65_535_999).contains(&team_value) {
        return None;
    }
    let running = ((team_value / 1000 * 207 / 6144) * 96 / divisor) * 1000;
    Some(running)
}
impl Projection {
    pub fn total(self) -> i64 {
        self.wages + self.running
    }
}
impl Finance {
    // Default career parameters; deliberately estimate full nominal/positive-form
    // wages rather than assuming reserve discounts or mod-specific overrides.
    pub fn project(self, market_values: impl Iterator<Item = i64>) -> Option<Projection> {
        if self.wage_divisor <= 0 || self.wage_divisor > 65_535 {
            return None;
        }
        let wages: i64 = market_values
            .map(|v| ((v / 1000 * 1000 / 768) * 96) / self.wage_divisor)
            .sum();
        let team_value = wages * self.wage_divisor;
        let running = ((team_value / 1000 * 207 / 6144) * 96 / self.wage_divisor) * 1000;
        Some(Projection {
            wages,
            running,
            team_value,
        })
    }
    pub fn weekly_cost(self) -> i64 {
        self.weekly_wages + self.weekly_running
    }

    // CPU club gate base is a uint16_t, so the opponent contribution is bounded.
    // League home is the largest possible career-club weight; this also covers cups.
    fn numerator(total: i64) -> i64 {
        (total.clamp(0, i32::MAX as i64) / 4000 * 10_000 + (65_535 / 4000) * 2000) / 16
    }
    pub fn worst_gate(self, total: i64) -> Option<i64> {
        (self.divisor > 0 && self.divisor <= 65_535).then(|| Self::numerator(total) / self.divisor)
    }
    pub fn required_divisor(self, total: i64) -> i64 {
        let total = total.max(self.total);
        if self.worst_gate(total).is_some_and(|v| v <= MAX_GATE) {
            return self.divisor;
        }
        // Only raise the divisor; do not reduce an already sufficient one.
        self.divisor
            .max((Self::numerator(total) + TARGET_GATE - 1) / TARGET_GATE)
            .max(1)
    }
    pub fn safe_for_boost(self, estimated: i64) -> bool {
        let current_repaired = Self {
            divisor: self.required_divisor(self.total),
            ..self
        };
        current_repaired
            .worst_gate(estimated.max(self.total))
            .is_some_and(|v| v <= MAX_GATE)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stock_wage_rounding_and_special_status() {
        assert_eq!(stock_wage(110, 100, 72), Some(190));
        assert_eq!(stock_wage(110, 66, 72), Some(124));
        assert_eq!(stock_wage(110, 33, 72), Some(61));
        assert_eq!(
            crate::players::wage_base_k(9, Some(-102), 0, Some(0)),
            Some((110, 66))
        );
        assert_eq!(
            crate::players::wage_base_k(9, Some(155), 0, Some(0)),
            Some((110, 33))
        );
        assert_eq!(crate::players::wage_base_k(9, Some(0), 2, None), None);
        assert_eq!(stock_running(22_646_160, 72), Some(1_016_000));
        assert_eq!(stock_running(66_000_000, 72), None);
    }
    #[test]
    fn saluzzo_regression() {
        let f = Finance {
            total: 22_502_088,
            divisor: 43,
            wage_divisor: 72,
            weekly_wages: 312529,
            weekly_running: 1010000,
        };
        assert_eq!(f.worst_gate(f.total), Some(81_805));
        assert_eq!(f.required_divisor(f.total), 56);
        let fixed = Finance { divisor: 56, ..f };
        assert_eq!(fixed.worst_gate(f.total), Some(62_814));
        assert_eq!(fixed.required_divisor(f.total), 56);
        assert!(!fixed.safe_for_boost(25_000_000));
        assert!(fixed.safe_for_boost(f.total));
    }
    #[test]
    fn zero_and_safe_divisors() {
        assert_eq!(
            Finance {
                total: 100_000,
                divisor: 40,
                wage_divisor: 72,
                weekly_wages: 0,
                weekly_running: 0
            }
            .required_divisor(100_000),
            40
        );
        assert!(
            Finance {
                total: 100_000,
                divisor: 0,
                wage_divisor: 72,
                weekly_wages: 0,
                weekly_running: 0
            }
            .required_divisor(100_000)
                > 0
        );
    }
}
