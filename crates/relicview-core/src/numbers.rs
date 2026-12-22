//! Number formatting shared by the front ends.

/// A count with thousands separators: 15000 -> "15,000".
pub fn with_thousands_separators(n: u64) -> String {
    let digits = n.to_string();
    let mut grouped = String::new();
    for (i, digit) in digits.chars().enumerate() {
        let digits_left = digits.len() - i;
        if i > 0 && digits_left.is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_by_thousands() {
        assert_eq!(with_thousands_separators(0), "0");
        assert_eq!(with_thousands_separators(750), "750");
        assert_eq!(with_thousands_separators(1000), "1,000");
        assert_eq!(with_thousands_separators(25000), "25,000");
        assert_eq!(with_thousands_separators(1234567), "1,234,567");
    }
}
