/// `KPakList::FileNameToId`.
///
/// Win32 `char` is signed, and `unsigned long` is 32-bit. Bytes above 127
/// enter the multiply as negative `int`s, then wrap as `u32`.
pub fn file_name_to_id(path: &[u8]) -> u32 {
    let mut id: u32 = 0;
    let mut index: i32 = 0;
    for &byte in path {
        index += 1;
        let mut c = byte;
        if (b'A'..=b'Z').contains(&c) {
            c += b'a' - b'A';
        }
        let signed: i32 = if c >= 128 { c as i32 - 256 } else { c as i32 };
        let term = index.wrapping_mul(signed) as u32;
        let sum = id.wrapping_add(term);
        let reduced = (sum as u64) % 0x8000_000b;
        id = (reduced as u32).wrapping_mul(0xffff_ffef);
    }
    id ^ 0x1234_5678
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapon_physics_table_id() {
        // GBK of `\settings\武器物理攻击对照表.txt`, including the leading slash.
        let gbk = [
            0x5c, 0x73, 0x65, 0x74, 0x74, 0x69, 0x6e, 0x67, 0x73, 0x5c, 0xce, 0xe4, 0xc6, 0xf7,
            0xce, 0xef, 0xc0, 0xed, 0xb9, 0xa5, 0xbb, 0xf7, 0xb6, 0xd4, 0xd5, 0xd5, 0xb1, 0xed,
            0x2e, 0x74, 0x78, 0x74,
        ];
        assert_eq!(file_name_to_id(&gbk), 0x4330_f15f);
    }
}
