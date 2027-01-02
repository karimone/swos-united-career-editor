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
// Legacy nationalities, cross-checked against the installed SWOS United national squads.
// A few legacy codes are shared by multiple teams. Do not guess a player's nationality.
pub fn nationality(code: Option<i64>) -> String {
    let Some(code) = code else {
        return "—".into();
    };
    let normalized = if (-128..0).contains(&code) {
        code + 256
    } else {
        code
    };
    const CODES: &[&str] = &[
        "ALB", "AUT", "BEL", "BUL", "CRO", "CYP", "CZE", "DEN", "ENG", "EST", "FRO", "FIN", "FRA",
        "GER", "GRE", "HUN", "ISL", "ISR", "ITA", "LVA", "LTU", "LUX", "MLT", "NED", "NIR", "NOR",
        "POL", "POR", "ROU", "RUS", "SMR", "SCO", "SVN", "SWE", "TUR", "UKR", "WAL", "YUG", "BLR",
        "SVK", "ESP", "ARM", "BIH", "AZE", "GEO", "SUI", "IRL", "MKD", "TKM", "LIE", "MDA", "CRC",
        "SLV", "GUA", "HON/HKG", "BAH", "MEX", "PAN", "USA", "BHR", "NCA", "BER", "JAM", "TRI",
        "CAN", "BRB", "SLV", "VIN", "ARG", "BOL", "BRA", "CHI", "COL", "ECU", "PAR", "SUR", "URU",
        "VEN", "GUY", "PER", "ALG", "RSA", "BOT", "BFA", "BDI", "LES", "COD", "ZAM", "GHA", "SEN",
        "CIV", "TUN", "MLI", "MAD", "CMR", "CHA", "UGA", "LBR", "MOZ", "KEN", "SUD", "SWZ", "ANG",
        "TOG", "ZIM", "EGY", "TAN", "NGA/NIG", "ETH", "GAB", "SLE", "BEN", "CGO", "GUI", "", "MAR",
        "GAM", "MWI", "JPN", "TPE", "IND/IDN", "BAN", "BRU", "IRN/IRQ", "JOR", "SRI", "SYR", "KOR",
        "IRN", "VIE", "MAS", "KSA", "YEM", "KUW", "LAO", "PRK", "OMA", "PAK", "PHI", "CHN", "SIN",
        "MRI", "MYA", "PNG", "THA", "UZB", "QAT", "UAE", "AUS", "NZL", "FIJ", "SOL",
    ];
    CODES
        .get(normalized as usize)
        .filter(|x| !x.is_empty())
        .map(|v| v.to_string())
        .unwrap_or_else(|| format!("Nat {normalized}"))
}

// SWOS has eight effective levels per skill; the high bit is preserved by automatic edits.
pub fn skill_level(raw: i64) -> i64 {
    raw & 7
}
pub fn skill_total(skills: &[i64; 7]) -> i64 {
    skills.iter().map(|v| skill_level(*v)).sum()
}
// Ten half-star bands reported by SWOS Forge 1.0.2, with effective skills 0–7.
// Market-value stars remain a separate, illustrative price-band rating.
const SKILL_BANDS: [i64; 10] = [3, 6, 10, 15, 21, 28, 33, 39, 46, 49];
pub fn value_stars(code: i64) -> i64 {
    (code.clamp(0, 49) / 5 + 1).min(10)
}
pub fn ability_stars(position: i64, skills: &[i64; 7], price: i64) -> i64 {
    if position == 0 {
        (price.clamp(0, 49) / 4 + 1).min(10)
    } else {
        (SKILL_BANDS
            .iter()
            .position(|v| skill_total(skills) <= *v)
            .unwrap_or(9)
            + 1) as i64
    }
}
pub fn next_skill_target(stars: i64) -> i64 {
    if stars >= 10 {
        49
    } else {
        SKILL_BANDS[(stars.clamp(1, 9) - 1) as usize] + 1
    }
}
pub fn previous_skill_target(stars: i64) -> i64 {
    if stars <= 1 {
        0
    } else {
        SKILL_BANDS[(stars.clamp(2, 10) - 2) as usize]
    }
}
// Reference: SWOS United's display value table and SWOS Forge's form interpretation.
// No special reserve/trialist or loan states are ever treated as normal form.
pub fn form_can_reset(form: Option<i64>, flags: i64) -> bool {
    flags & 2 == 0 && form.is_some_and(|v| (-100..=100).contains(&v))
}
pub fn special_status(form: Option<i64>, flags: i64) -> Option<&'static str> {
    match form.map(|v| v & 255) {
        Some(154) => Some("RES"),
        Some(155) => Some("TRIAL"),
        _ if flags & 2 != 0 => Some("LOAN"),
        _ => None,
    }
}
const VALUE_TIERS: [usize; 50] = [
    5, 5, 6, 8, 10, 13, 15, 17, 20, 21, 23, 25, 26, 28, 30, 32, 34, 35, 37, 38, 39, 40, 41, 42, 43,
    44, 45, 47, 48, 49, 51, 53, 54, 56, 57, 58, 59, 61, 62, 63, 65, 66, 67, 68, 69, 70, 71, 73, 76,
    76,
];
fn tier_k(tier: usize) -> i64 {
    match tier {
        0..=20 => tier as i64 * 5,
        21..=30 => 100 + (tier as i64 - 20) * 10,
        31..=34 => 200 + (tier as i64 - 30) * 25,
        35..=46 => 300 + (tier as i64 - 34) * 50,
        47..=48 => 900 + (tier as i64 - 46) * 50,
        49..=58 => 1000 + (tier as i64 - 48) * 100,
        59..=62 => 2000 + (tier as i64 - 58) * 250,
        63..=66 => 3000 + (tier as i64 - 62) * 500,
        67..=80 => 5000 + (tier as i64 - 66) * 1000,
        _ => 19000,
    }
}
pub fn actual_value(code: i64, form: Option<i64>, flags: i64) -> Option<i64> {
    if special_status(form, flags).is_some() {
        return None;
    }
    let base = *VALUE_TIERS.get(usize::try_from(code).ok()?)? as i64;
    let d = match code {
        0..=11 => 4,
        12..=17 => 5,
        18..=19 => 6,
        20..=28 => 7,
        29..=34 => 8,
        35..=37 => 9,
        38..=39 => 10,
        40..=42 => 12,
        _ => 15,
    };
    let form = form.unwrap_or(0).clamp(-100, 100) * (if flags & 1 != 0 { 2 } else { 1 });
    Some(tier_k((base + form / d).clamp(1, 80) as usize) * 1000)
}
// Stock United wage valuation: signed form bytes, including reserve/trialist
// modifiers stored separately by file slot. The regular price is the divisor index.
pub fn wage_base_k(
    code: i64,
    form: Option<i64>,
    flags: i64,
    modifier: Option<i64>,
) -> Option<(i64, i64)> {
    let base = *VALUE_TIERS.get(usize::try_from(code).ok()?)? as i64;
    let raw = form.filter(|v| (-128..=255).contains(v))?;
    let byte = raw as u8;
    if flags & 2 != 0 {
        return None;
    } // preserve loan-specific pay
    let (form, percent) = match byte {
        154 | 155 => {
            let m = modifier.filter(|v| (-128..=255).contains(v))? as u8 as i8 as i64;
            (m * 2, if byte == 154 { 66 } else { 33 })
        }
        _ => {
            let n = byte as i8 as i64;
            if !(-100..=100).contains(&n) {
                return None;
            }
            (n * if flags & 1 != 0 { 2 } else { 1 }, 100)
        }
    };
    let divisor = match code {
        0..=11 => 4,
        12..=17 => 5,
        18..=19 => 6,
        20..=28 => 7,
        29..=34 => 8,
        35..=37 => 9,
        38..=39 => 10,
        40..=42 => 12,
        _ => 15,
    };
    Some((
        tier_k((base + form / divisor).clamp(1, 80) as usize),
        percent,
    ))
}
pub fn money(value: i64) -> String {
    if value < 1_000_000 {
        format!("€{}K", value / 1000)
    } else {
        let v = format!("{:.2}", value as f64 / 1e6);
        format!("€{}M", v.trim_end_matches('0').trim_end_matches('.'))
    }
}
pub fn forecast_value(code: i64, form: Option<i64>, flags: i64) -> i64 {
    let nominal = VALUE_TIERS
        .get(code as usize)
        .map(|v| tier_k(*v) * 1000)
        .unwrap_or(19_000_000);
    nominal.max(actual_value(code, form, flags).unwrap_or(nominal))
}
pub fn price_cap(position: i64) -> i64 {
    if position == 0 {
        40
    } else {
        48
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nationality_and_ratings() {
        assert_eq!(nationality(Some(18)), "ITA");
        assert_eq!(nationality(Some(70)), "BRA");
        assert_eq!(nationality(Some(-108)), "AUS");
        assert_eq!(nationality(Some(148)), "AUS");
        assert_eq!(nationality(Some(54)), "HON/HKG");
        assert_eq!(nationality(Some(250)), "Nat 250");
        assert_eq!(skill_total(&[3, 11, 7, 15, 0, 8, 2]), 22);
        assert_eq!(ability_stars(7, &[15; 7], 0), 10);
        assert_eq!(ability_stars(0, &[0; 7], 40), 10);
        assert_eq!(value_stars(48), 10);
    }
    #[test]
    fn form_value_and_rating_regression() {
        for code in 1..=49 {
            assert_eq!(actual_value(code, Some(0), 0), Some(PRICES[code as usize]));
        }
        assert_eq!(actual_value(40, Some(0), 0), Some(4_500_000));
        assert_eq!(actual_value(40, Some(12), 0), Some(5_000_000));
        assert_eq!(actual_value(40, Some(12), 1), Some(6_000_000));
        assert_eq!(actual_value(40, Some(-101), 0), None);
        assert_eq!(special_status(Some(-102), 0), Some("RES"));
        assert_eq!(special_status(Some(-101), 0), Some("TRIAL"));
        assert_eq!(special_status(Some(0), 2), Some("LOAN"));
        assert!(!form_can_reset(Some(-101), 0));
        assert!(!form_can_reset(Some(-102), 0));
        assert!(!form_can_reset(Some(5), 2));
        assert_eq!(ability_stars(7, &[3, 0, 0, 0, 0, 0, 0], 1), 1);
        assert_eq!(ability_stars(7, &[4, 0, 0, 0, 0, 0, 0], 1), 2);
        assert_eq!(next_skill_target(5), 22);
    }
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
