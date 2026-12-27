// ================
// === i128 ops ===
// ================

pub const POW10: [i128; 39] = {
    let mut arr = [1i128; 39];
    let mut val = 1;
    let mut i = 0;
    loop {
        arr[i] = val;
        if i == 38 { break }
        val *= 10;
        i += 1;
    }
    arr
};

pub const P0:  i128 = 1;
pub const P1:  i128 = P0  * 10;
pub const P2:  i128 = P1  * 10;
pub const P3:  i128 = P2  * 10;
pub const P4:  i128 = P3  * 10;
pub const P5:  i128 = P4  * 10;
pub const P6:  i128 = P5  * 10;
pub const P7:  i128 = P6  * 10;
pub const P8:  i128 = P7  * 10;
pub const P9:  i128 = P8  * 10;
pub const P10: i128 = P9  * 10;
pub const P11: i128 = P10 * 10;
pub const P12: i128 = P11 * 10;
pub const P13: i128 = P12 * 10;
pub const P14: i128 = P13 * 10;
pub const P15: i128 = P14 * 10;
pub const P16: i128 = P15 * 10;
pub const P17: i128 = P16 * 10;
pub const P18: i128 = P17 * 10;
pub const P19: i128 = P18 * 10;
pub const P20: i128 = P19 * 10;
pub const P21: i128 = P20 * 10;
pub const P22: i128 = P21 * 10;
pub const P23: i128 = P22 * 10;
pub const P24: i128 = P23 * 10;
pub const P25: i128 = P24 * 10;
pub const P26: i128 = P25 * 10;
pub const P27: i128 = P26 * 10;
pub const P28: i128 = P27 * 10;
pub const P29: i128 = P28 * 10;
pub const P30: i128 = P29 * 10;
pub const P31: i128 = P30 * 10;
pub const P32: i128 = P31 * 10;
pub const P33: i128 = P32 * 10;
pub const P34: i128 = P33 * 10;
pub const P35: i128 = P34 * 10;
pub const P36: i128 = P35 * 10;
pub const P37: i128 = P36 * 10;
pub const P38: i128 = P37 * 10;

/// Get the index into `POW10` for rounding to a given number of digits (`0..=38`).
#[inline(always)]
pub(crate) const fn scale_index_for(digits: i64) -> usize {
    let digits = if digits < -19 { -19 } else if digits > 19 { 19 } else { digits };
    (19 - digits) as usize
}

/// Precomputed Granlund-Montgomery reciprocals `(M, s)` for exact division of any
/// `0 <= n <= 2^127` by `10^k = 2^k * 5^k` (`1 <= k <= 38`):
/// `floor(n / 10^k) == wide_mul_hi_u128(n >> k, M) >> s`.
const POW10_RECIP: [(u128, u8); 39] = [
    (0, 0),
    (0xcccc_cccc_cccc_cccc_cccc_cccc_cccc_cccd, 2),  // 10^1
    (0xa3d7_0a3d_70a3_d70a_3d70_a3d7_0a3d_70a4, 4),  // 10^2
    (0x8312_6e97_8d4f_df3b_645a_1cac_0831_26ea, 6),  // 10^3
    (0xd1b7_1758_e219_652b_d3c3_6113_404e_a4a9, 9),  // 10^4
    (0xa7c5_ac47_1b47_8423_0fcf_80dc_3372_1d54, 11), // 10^5
    (0x8637_bd05_af6c_69b5_a63f_9a49_c2c1_b110, 13), // 10^6
    (0xd6bf_94d5_e57a_42bc_3d32_9076_0469_1b4d, 16), // 10^7
    (0xabcc_7711_8461_cefc_fdc2_0d2b_36ba_7c3e, 18), // 10^8
    (0x8970_5f41_36b4_a597_3168_0a88_f895_3031, 20), // 10^9
    (0xdbe6_fece_bded_d5be_b573_440e_5a88_4d1c, 23), // 10^10
    (0xafeb_ff0b_cb24_aafe_f78f_69a5_1539_d749, 25), // 10^11
    (0x8cbc_cc09_6f50_88cb_f93f_87b7_442e_45d4, 27), // 10^12
    (0xe12e_1342_4bb4_0e13_2865_a5f2_06b0_6fba, 30), // 10^13
    (0xb424_dc35_095c_d80f_5384_84c1_9ef3_8c95, 32), // 10^14
    (0x901d_7cf7_3ab0_acd9_0f9d_3701_4bf6_0a11, 34), // 10^15
    (0xe695_94be_c44d_e15b_4c2e_be68_7989_a9b4, 37), // 10^16
    (0xb877_aa32_36a4_b449_09be_feb9_fad4_87c3, 39), // 10^17
    (0x9392_ee8e_921d_5d07_3aff_322e_6243_9fd0, 41), // 10^18
    (0xec1e_4a7d_b695_61a5_2b31_e9e3_d06c_32e6, 44), // 10^19
    (0xbce5_0864_9211_1aea_88f4_bb1c_a6bc_f585, 46), // 10^20
    (0x971d_a050_74da_7bee_d3f6_fc16_ebca_5e04, 48), // 10^21
    (0xf1c9_0080_baf7_2cb1_5324_c68b_12dd_6339, 51), // 10^22
    (0xc16d_9a00_9592_8a27_75b7_053c_0f17_8294, 53), // 10^23
    (0x9abe_14cd_4475_3b52_c492_6a96_7279_3543, 55), // 10^24
    (0xf796_87ae_d3ee_c551_3a83_ddbd_83f5_2205, 58), // 10^25
    (0xc612_0625_7658_9dda_9536_4afe_032a_819e, 60), // 10^26
    (0x9e74_d1b7_91e0_7e48_775e_a264_cf55_347e, 62), // 10^27
    (0xfd87_b5f2_8300_ca0d_8bca_9d6e_1888_53fd, 65), // 10^28
    (0xcad2_f7f5_359a_3b3e_096e_e458_13a0_4331, 67), // 10^29
    (0xa242_5ff7_5e14_fc31_a125_8379_a94d_028e, 69), // 10^30
    (0x81ce_b32c_4b43_fcf4_80ea_cf94_8770_ced8, 71), // 10^31
    (0xcfb1_1ead_4539_94ba_67de_18ed_a581_4af3, 74), // 10^32
    (0xa627_4bbd_d0fa_dd61_ecb1_ad8a_eacd_d58f, 76), // 10^33
    (0x84ec_3c97_da62_4ab4_bd5a_f13b_ef0b_113f, 78), // 10^34
    (0xd4ad_2dbf_c3d0_7787_955e_4ec6_4b44_e865, 81), // 10^35
    (0xaa24_2499_6973_92d2_dde5_0bd1_d5d0_b9ea, 83), // 10^36
    (0x881c_ea14_545c_7575_7e50_d641_77da_2e55, 85), // 10^37
    (0xd9c7_dced_53c7_2255_96e7_bd35_8c90_4a22, 88), // 10^38
];

/// Computes the high 128 bits of `a * b`.
#[inline(always)]
const fn wide_mul_hi_u128(a: u128, b: u128) -> u128 {
    let a0 = a as u64 as u128;
    let a1 = (a >> 64) as u64 as u128;
    let b0 = b as u64 as u128;
    let b1 = (b >> 64) as u64 as u128;

    let p00 = a0 * b0;
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let p11 = a1 * b1;

    let mid = (p00 >> 64) + (p01 as u64 as u128) + (p10 as u64 as u128);
    p11 + (p01 >> 64) + (p10 >> 64) + (mid >> 64)
}

/// Computes `floor(n / 10^idx)` exactly for all `0 <= n <= 2^127` and `1 <= idx <= 38`.
#[inline(always)]
pub(crate) const fn div_u128_by_pow10(n: u128, idx: usize) -> u128 {
    let (recip, shift) = POW10_RECIP[idx];
    wide_mul_hi_u128(n >> (idx as u32), recip) >> (shift as u32)
}

/// Returns the number of decimal digits in an `i128`.
///
/// This function calculates how many digits are needed to represent the absolute value of the input
/// number in base 10. The result is always in the range `1..=39`, inclusive. It uses a
/// fully-unrolled, balanced binary tree of comparisons for maximum performance.
///
/// # Tests
///
/// ```
/// use fixed_num::i128_ops::*;
///
/// assert_eq!(digit_count(0), 1);
/// for i in 1..=38 {
///     let j = i as i32;
///     assert_eq!(digit_count(POW10[i]-1), j);
///     assert_eq!(digit_count(POW10[i]),   j + 1);
/// }
/// assert_eq!(digit_count(i128::MAX), 39);
/// assert_eq!(digit_count(i128::MIN), 39);
/// ```
#[expect(clippy::cognitive_complexity)]
#[expect(clippy::collapsible_else_if)]
#[inline(always)]
pub const fn digit_count(n: i128) -> i32 {
    if n == i128::MIN {
        return 39;
    }
    let n = n.abs();

    if n < P19 {
        if n < P9 {
            if n < P4 {
                if n < P2 {
                    if n < P1 { 1 } else { 2 }
                } else {
                    if n < P3 { 3 } else { 4 }
                }
            } else {
                if n < P7 {
                    if n < P5 { 5 } else if n < P6 { 6 } else { 7 }
                } else {
                    if n < P8 { 8 } else { 9 }
                }
            }
        } else {
            if n < P14 {
                if n < P12 {
                    if n < P10 { 10 } else if n < P11 { 11 } else { 12 }
                } else {
                    if n < P13 { 13 } else { 14 }
                }
            } else {
                if n < P17 {
                    if n < P15 { 15 } else if n < P16 { 16 } else { 17 }
                } else {
                    if n < P18 { 18 } else { 19 }
                }
            }
        }
    } else {
        if n < P29 {
            if n < P24 {
                if n < P22 {
                    if n < P20 { 20 } else if n < P21 { 21 } else { 22 }
                } else {
                    if n < P23 { 23 } else { 24 }
                }
            } else {
                if n < P27 {
                    if n < P25 { 25 } else if n < P26 { 26 } else { 27 }
                } else {
                    if n < P28 { 28 } else { 29 }
                }
            }
        } else {
            if n < P34 {
                if n < P32 {
                    if n < P30 { 30 } else if n < P31 { 31 } else { 32 }
                } else {
                    if n < P33 { 33 } else { 34 }
                }
            } else {
                if n < P37 {
                    if n < P35 { 35 } else if n < P36 { 36 } else { 37 }
                } else {
                    if n < P38 { 38 } else { 39 }
                }
            }
        }
    }
}
