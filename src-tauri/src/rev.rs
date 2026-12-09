//! 内容版本令牌：`<16 位小写 hex FNV-1a 64>:<字节长度>`，缺失文件为 `"absent"`。
//!
//! 令牌只由文件字节决定，因此「读盘 → 算 rev」与「写盘 → 算 rev」必然一致。

/// 缺失文件的 rev。
pub const ABSENT: &str = "absent";

const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// FNV-1a 64 位。
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

/// 已有内容的 rev。
pub fn for_content(content: &str) -> String {
    let bytes = content.as_bytes();
    format!("{:016x}:{}", fnv1a64(bytes), bytes.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_content_differs_from_absent() {
        assert_ne!(for_content(""), ABSENT);
    }

    #[test]
    fn same_bytes_same_rev() {
        assert_eq!(for_content("- 第一条\n- 第二条"), for_content("- 第一条\n- 第二条"));
    }

    #[test]
    fn one_byte_change_changes_rev() {
        assert_ne!(for_content("- 第一条"), for_content("- 第二二条"));
        assert_ne!(for_content("a"), for_content("b"));
    }

    #[test]
    fn format_is_hex_and_byte_length() {
        let rev = for_content("日记");
        let (hash, len) = rev.split_once(':').unwrap();
        assert_eq!(hash.len(), 16);
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        assert_eq!(len, "6"); // 两个汉字 6 字节
        assert_eq!(rev, for_content("日记"));
    }

    #[test]
    fn fnv1a64_known_values() {
        assert_eq!(fnv1a64(b""), OFFSET_BASIS);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
    }
}
