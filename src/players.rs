// SWOS price tiers: https://paul.swos.eu/sensi/editing.htm
// The game may display the top tier (49) as €15M rather than €15M+.
pub const PRICES: [i64; 50] = [
    0, 25_000, 30_000, 40_000, 50_000, 65_000, 75_000, 85_000, 100_000, 110_000, 130_000, 150_000,
    160_000, 180_000, 200_000, 250_000, 300_000, 350_000, 450_000, 500_000, 550_000, 600_000,
    650_000, 700_000, 750_000, 800_000, 850_000, 950_000, 1_000_000, 1_100_000, 1_300_000,
    1_500_000, 1_600_000, 1_800_000, 1_900_000, 2_000_000, 2_250_000, 2_750_000, 3_000_000,
    3_500_000, 4_500_000, 5_000_000, 6_000_000, 7_000_000, 8_000_000, 9_000_000, 10_000_000,
    12_000_000, 15_000_000, 15_000_000,
];
pub fn price(code: i64) -> String {
    match code {
        0 => "€<25K".into(),
        49 => "€15M+".into(),
        1..=48 => {
            let v = PRICES[code as usize];
            if v < 1_000_000 {
                format!("€{}K", v / 1000)
            } else {
                let m = format!("{:.2}", v as f64 / 1_000_000.0);
                format!("€{}M", m.trim_end_matches('0').trim_end_matches('.'))
            }
        }
        _ => format!("Unknown ({code})"),
    }
}
pub fn role(position: i64) -> &'static str {
    match position {
        0 => "GK",
        1 => "RB",
        2 => "LB",
        3 => "D",
        4 => "RW",
        5 => "LW",
        6 => "M",
        7 => "A",
        _ => "?",
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn price_tiers() {
        assert_eq!(price(0), "€<25K");
        assert_eq!(price(20), "€550K");
        assert_eq!(price(36), "€2.25M");
        assert_eq!(price(37), "€2.75M");
        assert_eq!(price(42), "€6M");
        assert_eq!(price(48), "€15M");
        assert_eq!(price(49), "€15M+");
        assert!(PRICES.windows(2).all(|p| p[0] <= p[1]));
        assert_eq!(role(0), "GK");
        assert_eq!(role(7), "A");
    }
}
