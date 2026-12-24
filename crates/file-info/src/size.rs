/// Base usada para converter bytes em KB/MB/GB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeUnits {
    /// 1 KB = 1000 bytes (SI).
    Decimal,
    /// 1 KB = 1024 bytes, com rótulo "KB". É o que o Explorer do Windows mostra.
    Binary,
}

impl SizeUnits {
    const fn base(self) -> u64 {
        match self {
            Self::Decimal => 1000,
            Self::Binary => 1024,
        }
    }
}

const UNITS: [&str; 6] = ["KB", "MB", "GB", "TB", "PB", "EB"];

/// Formata um tamanho de forma legível em pt-BR, ex.: "1,5 MB", "123 GB", "512 bytes".
///
/// Valores abaixo de 100 levam uma casa decimal; acima disso a casa vira ruído.
pub fn format_size(bytes: u64, units: SizeUnits) -> String {
    let base = units.base();
    if bytes < base {
        return if bytes == 1 {
            "1 byte".to_owned()
        } else {
            format!("{bytes} bytes")
        };
    }

    let base = base as f64;
    let mut value = bytes as f64 / base;
    let mut idx = 0;
    while value >= base && idx < UNITS.len() - 1 {
        value /= base;
        idx += 1;
    }
    // O arredondamento pode empurrar 999,96 KB para "1000 KB"; nesse caso sobe de unidade.
    if round_for_display(value) >= base && idx < UNITS.len() - 1 {
        value /= base;
        idx += 1;
    }

    let number = if uses_integer(value) {
        format!("{value:.0}")
    } else {
        format!("{value:.1}").replace('.', ",")
    };
    format!("{number} {}", UNITS[idx])
}

/// Decide pelo valor já arredondado, para 99,96 virar "100" e não "100,0".
fn uses_integer(value: f64) -> bool {
    (value * 10.0).round() >= 1000.0
}

fn round_for_display(value: f64) -> f64 {
    if uses_integer(value) {
        value.round()
    } else {
        (value * 10.0).round() / 10.0
    }
}

/// Formata a contagem exata de bytes com separador de milhar pt-BR, ex.: "1.536.000 bytes".
pub fn format_bytes_exact(bytes: u64) -> String {
    let digits = bytes.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let unit = if bytes == 1 { "byte" } else { "bytes" };
    format!("{out} {unit}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use SizeUnits::{Binary, Decimal};

    #[test]
    fn small_values_stay_in_bytes() {
        assert_eq!(format_size(0, Decimal), "0 bytes");
        assert_eq!(format_size(1, Decimal), "1 byte");
        assert_eq!(format_size(999, Decimal), "999 bytes");
        assert_eq!(format_size(1023, Binary), "1023 bytes");
    }

    #[test]
    fn decimal_units() {
        assert_eq!(format_size(1000, Decimal), "1,0 KB");
        assert_eq!(format_size(1_500_000, Decimal), "1,5 MB");
        assert_eq!(format_size(99_960, Decimal), "100 KB");
        assert_eq!(format_size(123_456_789, Decimal), "123 MB");
        assert_eq!(format_size(4_700_000_000, Decimal), "4,7 GB");
    }

    #[test]
    fn binary_units() {
        assert_eq!(format_size(1024, Binary), "1,0 KB");
        assert_eq!(format_size(1536, Binary), "1,5 KB");
        assert_eq!(format_size(5 * 1024 * 1024, Binary), "5,0 MB");
        assert_eq!(format_size(1_500_000, Binary), "1,4 MB");
    }

    #[test]
    fn rounding_promotes_to_next_unit() {
        assert_eq!(format_size(999_950, Decimal), "1,0 MB");
        assert_eq!(format_size(1024 * 1024 - 1, Binary), "1,0 MB");
    }

    #[test]
    fn largest_value_does_not_overflow() {
        assert_eq!(format_size(u64::MAX, Decimal), "18,4 EB");
        assert_eq!(format_size(u64::MAX, Binary), "16,0 EB");
    }

    #[test]
    fn exact_bytes_use_thousands_separator() {
        assert_eq!(format_bytes_exact(0), "0 bytes");
        assert_eq!(format_bytes_exact(1), "1 byte");
        assert_eq!(format_bytes_exact(999), "999 bytes");
        assert_eq!(format_bytes_exact(1000), "1.000 bytes");
        assert_eq!(format_bytes_exact(1_536_000), "1.536.000 bytes");
        assert_eq!(
            format_bytes_exact(u64::MAX),
            "18.446.744.073.709.551.615 bytes"
        );
    }
}
