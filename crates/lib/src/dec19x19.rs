use rand::Rng;
use rand::SeedableRng;
use rand::rngs::StdRng;
use paste::paste;
use std::str::FromStr;
use fixed_num_helper::*;
use crate::ops::*;

pub use fixed_num_macro::*;

// ============
// === i256 ===
// ============
// Kept as feature-gated no-op bindings for backward compatibility with the `i256_ethnum` and
// `i256_arrow` crate features; arithmetic now uses dedicated wide-integer routines directly.

#[cfg(feature="i256_arrow")]
use arrow_buffer as _;

#[cfg(feature="i256_ethnum")]
use ethnum as _;

// =================
// === Constants ===
// =================

const FRAC_SCALE_U128: u128 = FRAC_SCALE_I128 as u128;
const FRAC_SCALE_U64: u64 = FRAC_SCALE_U128 as u64;
const HALF_FRAC_SCALE_U64: u64 = (FRAC_SCALE_U128 / 2) as u64;
const FIVE_POW_19: u64 = 19_073_486_328_125;
// (5^19)^(-1) mod 2^64: exact multiplicative inverse for divisibility by 10^19 = 2^19 * 5^19.
const INV_5_19_U64: u64 = 0x26b1_7250_6559_ce15;
const LOW_19_MASK: u32 = (1 << 19) - 1;
// floor(2^192 / 10^19) = 2^128 + RECIP_10_19_HI * 2^64 + RECIP_10_19_LO
const RECIP_10_19_HI: u128 = 0xd83c_94fb_6d2a_c34a;
const RECIP_10_19_LO: u128 = 0x5663_d3c7_a0d8_65ca;
const FRAC_SCALE_F64: f64 = FRAC_SCALE_I128 as f64;
const FRAC_SCALE_I128_HALF: i128 = FRAC_SCALE_I128 / 2;

// ================
// === Dec19x19 ===
// ================

/// A high-precision, high-performance fixed-point decimal type.
///
/// Internally, values are stored as `i128`, which supports 39 digits with the first digit never
/// exceeding `1`. The last 19 digits are interpreted as the fractional part. This allows all
/// operations to perform without rounding or approximations within the full range of exactly 19
/// fractional and 19 integer digits.
#[repr(transparent)]
pub struct Dec19x19 {
    pub repr: i128,
}

impl Dec19x19 {
    /// Creates a new `Dec19x19` from the given `i128` representation, assuming the last 19 digits
    /// are the fractional part.
    #[inline(always)]
    pub const fn from_repr(repr: i128) -> Self {
        Self { repr }
    }

    #[inline(always)]
    pub const fn is_zero(self) -> bool {
        self.repr == 0
    }
}

// =================
// === Std Impls ===
// =================
// Implemented manually to mark all methods as inline.

impl Copy for Dec19x19 {}
impl Clone for Dec19x19 {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl Default for Dec19x19 {
    #[inline(always)]
    fn default() -> Self {
        Self { repr: 0 }
    }
}

impl Eq for Dec19x19 {}
impl PartialEq for Dec19x19 {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.repr == other.repr
    }
}

impl Ord for Dec19x19 {
    #[inline(always)]
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.repr.cmp(&other.repr)
    }
}

impl PartialOrd for Dec19x19 {
    #[inline(always)]
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(nightly)]
impl std::iter::Step for Dec19x19 {
    #[inline(always)]
    fn forward(start: Self, count: usize) -> Self {
        Self::from_repr(<i128 as std::iter::Step>::forward(start.repr, count))
    }

    #[inline(always)]
    fn backward(start: Self, count: usize) -> Self {
        Self::from_repr(<i128 as std::iter::Step>::backward(start.repr, count))
    }

    #[inline(always)]
    unsafe fn forward_unchecked(start: Self, count: usize) -> Self {
        unsafe {
            Self::from_repr(<i128 as std::iter::Step>::forward_unchecked(start.repr, count))
        }
    }

    #[inline(always)]
    unsafe fn backward_unchecked(start: Self, count: usize) -> Self {
        unsafe {
            Self::from_repr(<i128 as std::iter::Step>::backward_unchecked(start.repr, count))
        }
    }

    #[inline(always)]
    fn steps_between(start: &Self, end: &Self) -> (usize, Option<usize>) {
        <i128 as std::iter::Step>::steps_between(&start.repr, &end.repr)
    }

    #[inline(always)]
    fn forward_checked(start: Self, count: usize) -> Option<Self> {
        <i128 as std::iter::Step>::forward_checked(start.repr, count).map(Self::from_repr)
    }

    #[inline(always)]
    fn backward_checked(start: Self, count: usize) -> Option<Self> {
        <i128 as std::iter::Step>::backward_checked(start.repr, count).map(Self::from_repr)
    }
}

// ==========================
// === Dec19x19 Constants ===
// ==========================

impl Dec19x19 {
    /// The biggest possible integer value that can be stored in a `Dec19x19`.
    ///
    /// # Tests
    ///
    /// ```
    /// # use fixed_num::*;
    /// assert_eq!(Dec19x19::MAX_INT, Dec19x19::MAX.trunc());
    /// ```
    pub const MAX_INT: Self = Dec19x19!(17_014_118_346_046_923_173);

    /// The smallest possible integer value that can be stored in a `Dec19x19`.
    ///
    /// # Tests
    ///
    /// ```
    /// # use fixed_num::*;
    /// assert_eq!(Dec19x19::MIN_INT, Dec19x19::MIN.trunc());
    /// ```
    pub const MIN_INT: Self = Dec19x19!(-17_014_118_346_046_923_173);

    /// The natural logarithm of 2 (`ln(2)`), accurate to all 19 decimal places of the `Dec19x19`
    /// fixed-point format.
    pub const LN_2: Self = Dec19x19!(0.693_147_180_559_945_309_4);

    /// The smallest possible value that can be stored in a `Dec19x19`.
    ///
    /// # Tests
    ///
    /// ```
    /// # use fixed_num::*;
    /// assert_eq!(Dec19x19::SMALLEST_STEP / Dec19x19!(2), Dec19x19!(0));
    /// ```
    pub const SMALLEST_STEP: Self = Dec19x19!(0.000_000_000_000_000_000_1);
}

// ==============
// === Random ===
// ==============

/// Generates a deterministic random `Dec19x19` value using a seed, an integer precision, and a
/// fractional precision. Never returns zero.
///
/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::rand] {
///     (0,  6, 0) => Dec19x19!(-758_415),
///     (1,  6, 0) => Dec19x19!(-717_558),
///     (2,  6, 0) => Dec19x19!(-149_577),
///     (3,  6, 0) => Dec19x19!(-442_649),
///     (4,  6, 0) => Dec19x19!( 658_419),
///     (5,  6, 0) => Dec19x19!( 165_296),
///
///     (6,  3, 0) => Dec19x19!(-787),
///     (7,  3, 0) => Dec19x19!(-354),
///     (8,  3, 0) => Dec19x19!( 745),
///     (9,  3, 0) => Dec19x19!( 163),
///     (10, 3, 0) => Dec19x19!(-211),
///     (11, 3, 0) => Dec19x19!(-719),
///
///     (12, 3, 3) => Dec19x19!(-698.488),
///     (13, 3, 3) => Dec19x19!( 354.710),
///     (14, 3, 3) => Dec19x19!( 807.648),
///     (15, 3, 3) => Dec19x19!(-392.145),
///     (16, 3, 3) => Dec19x19!(-243.552),
///     (17, 3, 3) => Dec19x19!( 378.313),
///
///     (18, 6, 6) => Dec19x19!( 428_879.493_071),
///     (19, 6, 6) => Dec19x19!( 414_719.622_665),
///     (20, 6, 6) => Dec19x19!( 154_184.335_022),
///     (21, 6, 6) => Dec19x19!( 335_592.781_210),
///     (22, 6, 6) => Dec19x19!(-562_472.732_119),
///     (23, 6, 6) => Dec19x19!(-990_435.673_210),
///
///     (0, 0, 6) => Dec19x19!(-0.758_415),
///     (1, 0, 6) => Dec19x19!(-0.617_558),
///     (2, 0, 6) => Dec19x19!(-0.049_577),
///     (3, 0, 6) => Dec19x19!(-0.342_649),
///     (4, 0, 6) => Dec19x19!( 0.658_419),
///     (5, 0, 6) => Dec19x19!( 0.065_296),
///
///     (1, 19, 19) => Dec19x19!(-7_175_586_050_193_843_404.647_199_936_274_331_797_4),
///
///     (0, 0, 0) => Dec19x19!(-7),
///     (1, 0, 0) => Dec19x19!(-6),
///     (2, 0, 0) => Dec19x19!(-1),
///     (3, 0, 0) => Dec19x19!(-3),
///     (4, 0, 0) => Dec19x19!(6),
///     (5, 0, 0) => Dec19x19!(1),
///
///     (1, 0..=9, 0..=9) => Dec19x19!(42545517.614973869),
///     (2, 0..=9, 0..=9) => Dec19x19!(-0.41),
///     (3, 0..=9, 0..=9) => Dec19x19!(-224053),
///     (4, 0..=9, 0..=9) => Dec19x19!(662259.83081),
///     (5, 0..=9, 0..=9) => Dec19x19!(-5.748),
/// });
/// ```
impl Rand for Dec19x19 {
    fn rand(seed: u64, int: impl IntoRandRange, frac: impl IntoRandRange) -> Self {
        let int_prec_range = int.into_rand_range();
        let frac_prec_range = frac.into_rand_range();
        assert!(*int_prec_range.end() <= 19);
        assert!(*frac_prec_range.end() <= 19);
        let mut rng = StdRng::seed_from_u64(seed);
        let int_prec = if int_prec_range.start() == int_prec_range.end() {
            *int_prec_range.start()
        } else {
            rng.random_range(int_prec_range)
        };
        let frac_prec = if frac_prec_range.start() == frac_prec_range.end() {
            *frac_prec_range.start()
        } else {
            rng.random_range(frac_prec_range)
        };

        let digit_count = (int_prec + frac_prec).max(1);
        let scale = 10_i128.pow(digit_count - 1);
        let max_val = scale - 1;
        let first_digit_start = if int_prec > 0 { 1 } else { 0 };
        let first_digit = rng.random_range(first_digit_start..=9);
        let mut val = first_digit * scale + rng.random_range(0..=max_val);
        if val == 0 {
            val = 1;
        }

        val *= 10_i128.pow(19 - frac_prec);
        if rng.random_bool(0.5) {
            val = -val;
        }
        Self::from_repr(val)
    }
}

// ====================
// === Impl Helpers ===
// ====================

macro_rules! impl_op_for_refs {
    ($op:ident :: $f:ident) => {
        impl<'t> $op<&'t Dec19x19> for &'t Dec19x19 {
            type Output = Dec19x19;
            #[inline(always)]
            fn $f(self, rhs: Self) -> Self::Output {
                $op::<Dec19x19>::$f(*self, *rhs)
            }
        }

        impl<'t> $op<&'t Dec19x19> for Dec19x19 {
            type Output = Dec19x19;
            #[inline(always)]
            fn $f(self, rhs: &'t Dec19x19) -> Self::Output {
                $op::<Dec19x19>::$f(self, *rhs)
            }
        }

        impl $op<Dec19x19> for &Dec19x19 {
            type Output = Dec19x19;
            #[inline(always)]
            fn $f(self, rhs: Dec19x19) -> Self::Output {
                $op::<Dec19x19>::$f(*self, rhs)
            }
        }
    };
}

#[cfg(nightly)]
macro_rules! const_impl {
    ($(#$meta:tt)* impl $($ts:tt)*) => {
        $(#$meta)*
        impl const $($ts)*
    };
}

#[cfg(not(nightly))]
macro_rules! const_impl {
    ($(#$meta:tt)* impl $($ts:tt)*) => {
        $(#$meta)*
        impl $($ts)*
    };
}

// =================
// === Max / Min ===
// =================

const_impl!{
/// The biggest possible value that can be stored in a `Dec19x19`, equal to
/// ```
/// # assert_eq!(fixed_num::Dec19x19!(
/// 17_014_118_346_046_923_173.168_730_371_588_410_572_7
/// # ).repr, i128::MAX);
/// ```
impl HasMax for Dec19x19 {
    const MAX: Self = Self { repr: i128::MAX };
    fn is_max(self) -> bool {
        self.repr == i128::MAX
    }
}}

const_impl!{
/// The smallest possible value that can be stored in a `Dec19x19`, equal to
/// ```
/// # assert_eq!(fixed_num::Dec19x19!(
/// -17_014_118_346_046_923_173.168_730_371_588_410_572_8
/// # ).repr, i128::MIN);
/// ```
impl HasMin for Dec19x19 {
    const MIN: Self = Self { repr: i128::MIN };
    fn is_min(self) -> bool {
        self.repr == i128::MIN
    }
}}

// ==============
// === Signum ===
// ==============

const_impl!{
/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::signum] {
///     (Dec19x19::MAX)   => Dec19x19!(1.0),
///     (Dec19x19!(3.0))  => Dec19x19!(1.0),
///     (Dec19x19!(0.0))  => Dec19x19!(0.0),
///     (Dec19x19!(-3.0)) => Dec19x19!(-1.0),
///     (Dec19x19::MIN)   => Dec19x19!(-1.0),
/// });
/// ```
impl Signum for Dec19x19 {
    #[inline(always)]
    fn signum(self) -> Self {
        Self { repr: self.signum_i128() * FRAC_SCALE_I128 }
    }

    #[inline(always)]
    fn signum_i128(self) -> i128 {
        self.repr.signum()
    }
}}

// ===========
// === Neg ===
// ===========

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::neg] {
///     (Dec19x19::MAX)   => Dec19x19::MIN + Dec19x19::SMALLEST_STEP,
///     (Dec19x19!(3.0))  => Dec19x19!(-3.0),
///     (Dec19x19!(0.0))  => Dec19x19!(0.0),
///     (Dec19x19!(-3.0)) => Dec19x19!(3.0),
///     (Dec19x19::MIN)   => Dec19x19::MAX,
///     ((Dec19x19::MIN + Dec19x19::SMALLEST_STEP)) => Dec19x19::MAX,
/// });
/// ```
impl Neg for Dec19x19 {
    type Output = Self;
    #[inline(always)]
    fn neg(self) -> Self::Output {
        if self == Self::MIN {
            Self::MAX
        } else {
            Self::from_repr(-self.repr)
        }
    }
}

// ===========
// === Abs ===
// ===========

const_impl!{
/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check!( [Dec19x19::abs] {
///     (Dec19x19::MAX)   => Dec19x19::MAX,
///     (Dec19x19!(3.0))  => Dec19x19!(3.0),
///     (Dec19x19!(0.0))  => Dec19x19!(0.0),
///     (Dec19x19!(-3.0)) => Dec19x19!(3.0),
///     (Dec19x19::MIN)   => Dec19x19::MAX,
/// });
/// ```
impl Abs for Dec19x19 {
    #[inline(always)]
    fn abs(self) -> Self {
        if self.is_min() {
            return Self::MAX;
        }
        Self { repr: self.repr.abs() }
    }
}}

// ===========
// === Rem ===
// ===========

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check!( [Dec19x19::rem] {
///     (Dec19x19!(14.7), Dec19x19!(5))             => Dec19x19!(4.7),
///     (Dec19x19!(14.7), Dec19x19!(0))             => Dec19x19!(14.7),
///     (Dec19x19!(14.7), Dec19x19::SMALLEST_STEP)  => Dec19x19!(0),
///     (Dec19x19::MAX,   Dec19x19::SMALLEST_STEP)  => Dec19x19!(0),
///     (Dec19x19::MIN,   -Dec19x19::SMALLEST_STEP) => Dec19x19!(0),
///     (Dec19x19::MAX,   Dec19x19::MAX)            => Dec19x19!(0),
///     (Dec19x19::MIN,   Dec19x19::MIN)            => Dec19x19!(0),
///     (Dec19x19::MAX,   Dec19x19::MIN)            => Dec19x19::MAX,
///     (Dec19x19::MIN,   Dec19x19::MAX)            => -Dec19x19::SMALLEST_STEP,
/// });
/// ```
impl Rem for Dec19x19 {
    type Output = Self;
    #[inline(always)]
    fn rem(self, rhs: Self) -> Self::Output {
        if rhs.repr == 0 {
            self
        } else if self == Self::MIN && rhs == -Self::SMALLEST_STEP {
            Dec19x19!(0)
        } else {
            Self { repr: self.repr % rhs.repr }
        }
    }
}

// ===========
// === Add ===
// ===========

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check!( [Dec19x19::add, Dec19x19::checked_add] {
///     (Dec19x19::MAX, Dec19x19::MIN) => -Dec19x19::SMALLEST_STEP,
///     (Dec19x19::MAX - Dec19x19!(1), Dec19x19!(1)) => Dec19x19::MAX,
///     (Dec19x19::MAX, Dec19x19!(0)) => Dec19x19::MAX,
///     (Dec19x19::MIN, Dec19x19!(0)) => Dec19x19::MIN,
///     (Dec19x19::MAX, Dec19x19::SMALLEST_STEP) => FAIL,
///     (Dec19x19::MAX, Dec19x19!(1)) => FAIL,
///     (Dec19x19::MIN, -Dec19x19::SMALLEST_STEP) => FAIL
/// });
/// ```
///
/// # Fuzzy
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// fuzzy2::<Dec19x19, BigDecimal>(Series::new(0..=18, 0..=19), Series::new(0..=18, 0..=19),
///     |(f1, b1), (f2, b2)| should_eq(f1 + f2, b1 + b2)
/// );
/// ```
impl Add for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn add(self, rhs: Self) -> Self {
        self.unchecked_add(rhs)
    }
}

const_impl!{ impl UncheckedAdd for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn unchecked_add(self, rhs: Self) -> Self {
        Self::from_repr(self.repr + rhs.repr)
    }
}}

const_impl!{ impl CheckedAdd for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn checked_add(self, rhs: Self) -> Option<Self> {
        if let Some(result) = self.repr.checked_add(rhs.repr) {
            Some(Self::from_repr(result))
        } else {
            None
        }
    }
}}

const_impl!{
/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::saturating_add] {
///     (Dec19x19::MAX,  Dec19x19::SMALLEST_STEP) => Dec19x19::MAX,
///     (Dec19x19::MIN, -Dec19x19::SMALLEST_STEP) => Dec19x19::MIN,
/// });
/// ```
impl SaturatingAdd for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn saturating_add(self, rhs: Self) -> Self {
        if let Some(result) = self.checked_add(rhs) {
            result
        } else if self.signum_i128() >= 0 {
            Self::MAX
        } else {
            Self::MIN
        }
    }
}}

impl AddAssign for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl_op_for_refs!(Add::add);

// ===========
// === Sub ===
// ===========

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check!( [Dec19x19::sub, Dec19x19::checked_sub] {
///     (Dec19x19::MIN + Dec19x19!(1), Dec19x19!(1)) => Dec19x19::MIN,
///     (-Dec19x19::SMALLEST_STEP, Dec19x19::MIN) => Dec19x19::MAX,
///     (Dec19x19::MIN, Dec19x19::SMALLEST_STEP) => FAIL,
///     (Dec19x19::MIN, Dec19x19!(1)) => FAIL,
///     (Dec19x19!(0), Dec19x19::MIN) => FAIL,
/// });
/// ```
///
/// # Fuzzy
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// fuzzy2::<Dec19x19, BigDecimal>(Series::new(0..=18, 0..=19), Series::new(0..=18, 0..=19),
///     |(f1, b1), (f2, b2)| should_eq(f1 - f2, b1 - b2)
/// );
/// ```
impl Sub for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn sub(self, rhs: Self) -> Self {
        self.unchecked_sub(rhs)
    }
}

const_impl!{ impl UncheckedSub for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn unchecked_sub(self, rhs: Self) -> Self {
        Self::from_repr(self.repr - rhs.repr)
    }
}}

const_impl!{ impl CheckedSub for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn checked_sub(self, rhs: Self) -> Option<Self> {
        if let Some(result) = self.repr.checked_sub(rhs.repr) {
            Some(Self::from_repr(result))
        } else {
            None
        }
    }
}}

const_impl!{
/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::saturating_sub] {
///     (Dec19x19::MIN, Dec19x19!(1))  => Dec19x19::MIN,
///     (Dec19x19!(10), Dec19x19::MIN) => Dec19x19::MAX,
///     (Dec19x19!(0), Dec19x19::MIN)  => Dec19x19::MAX,
/// });
/// ```
impl SaturatingSub for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn saturating_sub(self, rhs: Self) -> Self {
        if let Some(result) = self.checked_sub(rhs) {
            result
        } else if self.signum_i128() >= 0 {
            Self::MAX
        } else {
            Self::MIN
        }
    }
}}

impl SubAssign for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl_op_for_refs!(Sub::sub);

// ==========
// === Mul ==
// ==========

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check!(
///     [
///         Dec19x19::unchecked_mul_no_opt,
///         Dec19x19::unchecked_mul_opt,
///         Dec19x19::checked_mul_no_opt,
///         Dec19x19::checked_mul_opt,
///     ] {
///     (Dec19x19!(20), Dec19x19!(2.2)) => Dec19x19!(44.0),
///     (Dec19x19::MAX, Dec19x19!(10)) => FAIL,
///     (Dec19x19::MAX - Dec19x19!(10), Dec19x19!(2)) => FAIL,
/// });
/// ```
///
/// # Fuzzy
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// let series = [
///     Series::new(0..=9, 0..=19),
///     Series::new(9, 19),
///     Series::new(0, 19),
///     Series::new(9, 0),
/// ];
/// for s in series {
///     fuzzy2::<Dec19x19, BigDecimal>(s.clone(), s,
///         |(f1, b1), (f2, b2)| {
///             should_eq(f1.unchecked_mul_opt(f2), b1.clone() * b2.clone());
///             should_eq(f1.unchecked_mul_no_opt(f2), b1.clone() * b2.clone());
///             should_eq(f1.checked_mul_opt(f2).unwrap(), b1.clone() * b2.clone());
///             should_eq(f1.checked_mul_no_opt(f2).unwrap(), b1 * b2);
///         }
///     );
/// }
/// ```
impl Mul for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn mul(self, rhs: Self) -> Self {
        self.unchecked_mul(rhs)
    }
}

/// Computes the exact 256-bit unsigned product `(p3, p2, p1, p0)` of two `u128` values
/// in base `2^64` (most-significant limb first).
#[inline(always)]
const fn wide_mul_u128(a: u128, b: u128) -> (u64, u64, u64, u64) {
    let a0 = a as u64 as u128;
    let a1 = (a >> 64) as u64 as u128;
    let b0 = b as u64 as u128;
    let b1 = (b >> 64) as u64 as u128;

    let p00 = a0 * b0;
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let p11 = a1 * b1;

    let mid = (p00 >> 64) + (p01 as u64 as u128) + (p10 as u64 as u128);
    let hi = p11 + (p01 >> 64) + (p10 >> 64) + (mid >> 64);
    ((hi >> 64) as u64, hi as u64, mid as u64, p00 as u64)
}

/// Computes `floor((p2 * 2^128 + p1 * 2^64 + p0) / 10^19)` exactly for all
/// `p2 < 5_000_000_000_000_000_000` (i.e. whenever the quotient fits in `0..=i128::MAX`).
#[inline(always)]
const fn div_u192_by_10_19(p2: u64, p1: u64, p0: u64) -> u128 {
    let p2_128 = p2 as u128;
    let p1_128 = p1 as u128;
    // p2 < 5e18 < 0.272 * 2^64, RECIP_10_19_LO < 0.338 * 2^64, RECIP_10_19_HI < 0.845 * 2^64,
    // so t < 0.937 * 2^128 and cannot overflow u128.
    let t = p2_128 * RECIP_10_19_LO + p1_128 * RECIP_10_19_HI + (p0 as u128);
    let q_est = ((p2_128 << 64) | p1_128) + p2_128 * RECIP_10_19_HI + (t >> 64);

    // Since 10^19 = 5^19 * 2^19 and 0 <= q - q_est <= 2,
    // (P >> 19) - q_est * 5^19 < 3 * 5^19 < 2^46 << 2^64, so 64-bit modular arithmetic is exact.
    let x0 = (p0 >> 19) | (p1 << 45);
    let rem = x0.wrapping_sub((q_est as u64).wrapping_mul(FIVE_POW_19));
    let adj = ((rem >= FIVE_POW_19) as u64) + ((rem >= 2 * FIVE_POW_19) as u64);
    q_est + (adj as u128)
}

#[inline(always)]
const fn checked_mul_wide(lhs: i128, rhs: i128) -> Option<i128> {
    let neg = (lhs ^ rhs) < 0;
    let ua = lhs.unsigned_abs();
    let ub = rhs.unsigned_abs();
    let (p3, p2, p1, p0) = wide_mul_u128(ua, ub);
    // Exact product P = ua * ub satisfies floor(P / 10^19) <= i128::MAX iff P < 2^127 * 10^19
    // = (10^19 / 2) * 2^128, i.e. p3 == 0 and p2 < 5_000_000_000_000_000_000.
    if (p3 != 0) | (p2 >= HALF_FRAC_SCALE_U64) {
        return None;
    }
    let mag = div_u192_by_10_19(p2, p1, p0);
    let repr = mag as i128;
    Some(if neg { -repr } else { repr })
}

#[inline(always)]
const fn checked_mul_wide_opt(lhs: i128, rhs: i128) -> Option<i128> {
    let neg = (lhs ^ rhs) < 0;
    let ua = lhs.unsigned_abs();
    let ub = rhs.unsigned_abs();

    // Fast path for integer RHS (ub divisible by 10^19 = 2^19 * 5^19).
    // Testing the low 19 bits rejects 99.9998% of fractional inputs in a single instruction.
    if (ub as u32) & LOW_19_MASK == 0 {
        let u_shr = ub >> 19;
        let bi = (u_shr as u64).wrapping_mul(INV_5_19_U64);
        if (bi as u128) * (FIVE_POW_19 as u128) == u_shr {
            let bi128 = bi as u128;
            let lo = (ua as u64 as u128) * bi128;
            let hi = ((ua >> 64) as u64 as u128) * bi128 + (lo >> 64);
            if hi >= (1u128 << 63) {
                return None;
            }
            let mag = (hi << 64) | (lo as u64 as u128);
            let repr = mag as i128;
            return Some(if neg { -repr } else { repr });
        }
    }

    let (p3, p2, p1, p0) = wide_mul_u128(ua, ub);
    if (p3 != 0) | (p2 >= HALF_FRAC_SCALE_U64) {
        return None;
    }
    let mag = div_u192_by_10_19(p2, p1, p0);
    let repr = mag as i128;
    Some(if neg { -repr } else { repr })
}

impl Dec19x19 {
    /// Multiplication without checking for overflow and no optimization for LHS or RHS being ints
    /// or fracs only. You probably want to use `Dec19x19::mul` with `mul_opt` flag disabled
    /// instead.
    #[track_caller]
    #[inline(always)]
    pub fn unchecked_mul_no_opt(self, rhs: Self) -> Self {
        Self { repr: checked_mul_wide(self.repr, rhs.repr).expect("Overflow") }
    }

    /// Multiplication without checking for overflow and optimization for LHS or RHS being ints or
    /// fracs only. You probably want to use `Dec19x19::mul` with `mul_opt` flag enabled instead
    /// (default).
    #[track_caller]
    #[inline(always)]
    pub fn unchecked_mul_opt(self, rhs: Self) -> Self {
        Self { repr: checked_mul_wide_opt(self.repr, rhs.repr).expect("Overflow") }
    }

    /// Multiplication with checking for overflow and no optimization for LHS or RHS being ints. You
    /// probably want to use `Dec19x19::checked_mul` with `mul_opt` flag disabled instead.
    #[track_caller]
    #[inline(always)]
    pub fn checked_mul_no_opt(self, rhs: Self) -> Option<Self> {
        checked_mul_wide(self.repr, rhs.repr).map(Self::from_repr)
    }

    /// Multiplication with checking for overflow and optimization for LHS or RHS being ints. You
    /// probably want to use `Dec19x19::checked_mul` with `mul_opt` flag enabled instead.
    #[track_caller]
    #[inline(always)]
    pub fn checked_mul_opt(self, rhs: Self) -> Option<Self> {
        checked_mul_wide_opt(self.repr, rhs.repr).map(Self::from_repr)
    }
}

impl UncheckedMul for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn unchecked_mul(self, rhs: Self) -> Self {
        #[cfg(feature = "mul_opt")]
        { self.unchecked_mul_opt(rhs) }
        #[cfg(not(feature = "mul_opt"))]
        { self.unchecked_mul_no_opt(rhs) }
    }
}

impl CheckedMul for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn checked_mul(self, rhs: Self) -> Option<Self> {
        #[cfg(feature = "mul_opt")]
        { self.checked_mul_opt(rhs) }
        #[cfg(not(feature = "mul_opt"))]
        { self.checked_mul_no_opt(rhs) }
    }
}

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::saturating_mul] {
///     (Dec19x19::MAX - Dec19x19!(10), Dec19x19!(2)) => Dec19x19::MAX,
///     (Dec19x19::MAX - Dec19x19!(10), Dec19x19!(-2)) => Dec19x19::MIN,
/// });
/// ```
impl SaturatingMul for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn saturating_mul(self, rhs: Self) -> Self {
        self.checked_mul(rhs).unwrap_or_else(||
            if self.signum_i128() * rhs.signum_i128() > 0 { Self::MAX } else { Self::MIN },
        )
    }
}

impl MulAssign for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn mul_assign(&mut self, rhs: Self) {
        *self = *self * rhs;
    }
}

impl_op_for_refs!(Mul::mul);

// ===========
// === Div ===
// ===========

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::div, Dec19x19::checked_div] {
///     (Dec19x19!(20), Dec19x19!(0.2)) => Dec19x19!(100.0),
///     (Dec19x19::MAX, Dec19x19!(-1)) => Dec19x19::MIN + Dec19x19::SMALLEST_STEP,
///     (Dec19x19::MIN + Dec19x19::SMALLEST_STEP, Dec19x19!(-1)) => Dec19x19::MAX,
///     (Dec19x19::MAX - Dec19x19!(10), Dec19x19!(0.1)) => FAIL,
///     (Dec19x19::MAX - Dec19x19!(10), Dec19x19!(0)) => FAIL,
///     (Dec19x19!(10), Dec19x19!(0)) => FAIL,
///     (Dec19x19::MAX, Dec19x19!(0.1)) => FAIL,
/// });
/// ```
///
/// # Fuzzy
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// fuzzy2::<Dec19x19, BigDecimal>(Series::new(0..=9, 0..=9), Series::new(0..=9, 0..=9),
///     |(f1, b1), (f2, b2)| should_eq(f1 / f2, b1 / b2)
/// );
/// ```
impl Div for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn div(self, rhs: Self) -> Self {
        self.unchecked_div(rhs)
    }
}

/// Computes `floor(n / 10^19)` exactly for all `0 <= n <= 2^127` (all `i128::unsigned_abs()`).
#[inline(always)]
const fn div_u128_by_10_19(n: u128) -> u64 {
    let n1 = (n >> 64) as u64 as u128;
    let n0 = n as u64 as u128;
    let t = n1 * RECIP_10_19_HI + n0;
    let q_est = (n1 + (t >> 64)) as u64;
    let x0 = (n >> 19) as u64;
    let rem = x0.wrapping_sub(q_est.wrapping_mul(FIVE_POW_19));
    q_est + ((rem >= FIVE_POW_19) as u64) + ((rem >= 2 * FIVE_POW_19) as u64)
}

/// Computes `n / 10^19` (truncating toward zero) for any `i128`.
#[inline(always)]
const fn div_i128_by_10_19(n: i128) -> i128 {
    let q = div_u128_by_10_19(n.unsigned_abs()) as i128;
    if n < 0 { -q } else { q }
}

/// Computes the exact 192-bit unsigned product `(p2, p1, p0)` of `a: u128` and `b: u64`.
#[inline(always)]
const fn mul_u128_by_u64(a: u128, b: u64) -> (u64, u64, u64) {
    let a0 = a as u64 as u128;
    let a1 = (a >> 64) as u64 as u128;
    let b128 = b as u128;
    let lo = a0 * b128;
    let hi = a1 * b128 + (lo >> 64);
    ((hi >> 64) as u64, hi as u64, lo as u64)
}

/// Lookup table for Möller-Granlund Algorithm 3 (`invert_limb`):
/// `RECIP_TABLE[d9 - 256] = floor((2^19 - 3 * 2^8) / d9)` for `d9 in 256..=511`.
const RECIP_TABLE: [u16; 256] = {
    let mut t = [0u16; 256];
    let mut i = 0usize;
    while i < 256 {
        let d9 = (i + 256) as u32;
        t[i] = (((1u32 << 19) - 3 * (1u32 << 8)) / d9) as u16;
        i += 1;
    }
    t
};

/// Möller-Granlund Algorithm 3: computes `floor((2^128 - 1) / d) - 2^64` for `d >= 2^63`.
#[inline(always)]
const fn invert_limb(d: u64) -> u64 {
    let d0 = d & 1;
    let d9 = (d >> 55) as usize;
    let d40 = (d >> 24) + 1;
    let d63 = (d >> 1) + d0;

    let v0 = RECIP_TABLE[d9 - 256] as u64;
    let v1 = (v0 << 11) - (((v0 * v0) * d40) >> 40) - 1;
    let v2 = (v1 << 13) + ((v1 * ((1u64 << 60) - v1 * d40)) >> 47);
    let e = (0u64.wrapping_sub(v2.wrapping_mul(d63))).wrapping_add((v2 >> 1).wrapping_mul(d0));
    let mut v3 = (v2 << 31).wrapping_add((((v2 as u128) * (e as u128)) >> 65) as u64);

    // v3 is in {exact - 1, exact}; increment iff (2^64 + v3 + 1) * d < 2^128.
    let p = ((v3 as u128) + 1) * (d as u128);
    if (p >> 64) + (d as u128) < (1u128 << 64) {
        v3 += 1;
    }
    v3
}

/// Möller-Granlund Algorithm 6: computes `floor((2^192 - 1) / (d1 * 2^64 + d0)) - 2^64`
/// for `d1 >= 2^63`.
#[inline(always)]
const fn invert_limb_3by2(d1: u64, d0: u64) -> u64 {
    let mut v = invert_limb(d1);
    let mut p = d1.wrapping_mul(v);
    let (p2, carry) = p.overflowing_add(d0);
    p = p2;
    if carry {
        v = v.wrapping_sub(1);
        if p >= d1 {
            v = v.wrapping_sub(1);
            p = p.wrapping_sub(d1);
        }
        p = p.wrapping_sub(d1);
    }
    let t = (v as u128) * (d0 as u128);
    let t1 = (t >> 64) as u64;
    let t0 = t as u64;
    let (p3, carry2) = p.overflowing_add(t1);
    if carry2 {
        v = v.wrapping_sub(1);
        let rem = ((p3 as u128) << 64) | (t0 as u128);
        let d = ((d1 as u128) << 64) | (d0 as u128);
        if rem >= d {
            v = v.wrapping_sub(1);
        }
    }
    v
}

/// Möller-Granlund Algorithm 4: divides `(u1 * 2^64 + u0)` by normalized `d >= 2^63`
/// with `u1 < d` and `v = invert_limb(d)`. Returns `(quotient, remainder)`.
#[inline(always)]
const fn divmod_2by1(u1: u64, u0: u64, d: u64, v: u64) -> (u64, u64) {
    let q = (v as u128) * (u1 as u128) + (((u1 as u128) << 64) | (u0 as u128));
    let mut q1 = ((q >> 64) as u64).wrapping_add(1);
    let q0 = q as u64;
    let mut r = u0.wrapping_sub(q1.wrapping_mul(d));
    if r > q0 {
        q1 = q1.wrapping_sub(1);
        r = r.wrapping_add(d);
    }
    if r >= d {
        q1 = q1.wrapping_add(1);
        r = r.wrapping_sub(d);
    }
    (q1, r)
}

/// Möller-Granlund Algorithm 5: divides `(u2 * 2^128 + u1 * 2^64 + u0)` by normalized
/// `(d1 * 2^64 + d0)` with `d1 >= 2^63`, `(u2, u1) < (d1, d0)`, and `v = invert_limb_3by2(d1, d0)`.
/// Returns `(quotient, rem_hi, rem_lo)`.
#[inline(always)]
const fn divmod_3by2(u2: u64, u1: u64, u0: u64, d1: u64, d0: u64, v: u64) -> (u64, u64, u64) {
    let q = (v as u128) * (u2 as u128) + (((u2 as u128) << 64) | (u1 as u128));
    let mut q1 = (q >> 64) as u64;
    let q0 = q as u64;
    let r1 = u1.wrapping_sub(q1.wrapping_mul(d1));
    let t = (d0 as u128) * (q1 as u128);
    let d = ((d1 as u128) << 64) | (d0 as u128);
    let mut r = (((r1 as u128) << 64) | (u0 as u128)).wrapping_sub(t).wrapping_sub(d);
    q1 = q1.wrapping_add(1);
    if ((r >> 64) as u64) >= q0 {
        q1 = q1.wrapping_sub(1);
        r = r.wrapping_add(d);
    }
    if r >= d {
        q1 = q1.wrapping_add(1);
        r = r.wrapping_sub(d);
    }
    (q1, (r >> 64) as u64, r as u64)
}

/// Divides a 192-bit unsigned integer `(n2, n1, n0)` by `d: u128` (`d > 0`),
/// returning `Some(floor(N / d))` if the quotient fits in `u128`, or `None` on overflow.
#[inline(always)]
const fn div_u192_by_u128(n2: u64, n1: u64, n0: u64, d: u128) -> Option<u128> {
    let d1 = (d >> 64) as u64;
    if d1 == 0 {
        // 1-limb divisor: d fits in u64.
        let d0 = d as u64;
        if n2 >= d0 {
            return None;
        }
        let s = d0.leading_zeros();
        let dn = d0 << s;
        let (a2, a1, a0) = if s == 0 {
            (n2, n1, n0)
        } else {
            let rs = 64 - s;
            ((n2 << s) | (n1 >> rs), (n1 << s) | (n0 >> rs), n0 << s)
        };
        let v = invert_limb(dn);
        let (q1, r1) = if a2 == 0 && a1 < dn {
            (0, a1)
        } else {
            divmod_2by1(a2, a1, dn, v)
        };
        let (q0, _) = divmod_2by1(r1, a0, dn, v);
        Some(((q1 as u128) << 64) | (q0 as u128))
    } else {
        // 2-limb divisor: normalize d so MSB of b1 is set.
        let s = d1.leading_zeros();
        let b = d << s;
        let b1 = (b >> 64) as u64;
        let b0 = b as u64;
        let (a3, a2, a1, a0) = if s == 0 {
            (0u64, n2, n1, n0)
        } else {
            let rs = 64 - s;
            (
                n2 >> rs,
                (n2 << s) | (n1 >> rs),
                (n1 << s) | (n0 >> rs),
                n0 << s,
            )
        };
        let a_hi = ((a3 as u128) << 64) | (a2 as u128);
        if a_hi >= b {
            return None;
        }
        let v = invert_limb_3by2(b1, b0);
        if a3 == 0 && (((a2 as u128) << 64) | (a1 as u128)) < b {
            let (q0, _, _) = divmod_3by2(a2, a1, a0, b1, b0, v);
            Some(q0 as u128)
        } else {
            let (q1, r1, r0) = divmod_3by2(a3, a2, a1, b1, b0, v);
            let (q0, _, _) = divmod_3by2(r1, r0, a0, b1, b0, v);
            Some(((q1 as u128) << 64) | (q0 as u128))
        }
    }
}

#[inline(always)]
const fn checked_div_wide(lhs: i128, rhs: i128) -> Option<i128> {
    if rhs == 0 {
        return None;
    }
    if lhs == 0 {
        return Some(0);
    }
    let neg = (lhs ^ rhs) < 0;
    let ua = lhs.unsigned_abs();
    let ub = rhs.unsigned_abs();
    let (n2, n1, n0) = mul_u128_by_u64(ua, FRAC_SCALE_U64);
    let Some(q) = div_u192_by_u128(n2, n1, n0, ub) else {
        return None;
    };
    let max_mag = (i128::MAX as u128) + (neg as u128);
    if q > max_mag {
        return None;
    }
    let repr = if neg {
        0u128.wrapping_sub(q) as i128
    } else {
        q as i128
    };
    Some(repr)
}

impl UncheckedDiv for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn unchecked_div(self, rhs: Self) -> Self {
        Self::from_repr(
            checked_div_wide(self.repr, rhs.repr)
                .expect("Overflow or division by zero in Dec19x19 division"),
        )
    }
}

impl CheckedDiv for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn checked_div(self, rhs: Self) -> Option<Self> {
        checked_div_wide(self.repr, rhs.repr).map(Self::from_repr)
    }
}

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// assert_eq!((Dec19x19::MAX - Dec19x19!(10)).saturating_div(Dec19x19!(0.1)), Dec19x19::MAX);
/// assert_eq!((Dec19x19::MAX - Dec19x19!(10)).saturating_div(Dec19x19!(-0.1)), Dec19x19::MIN);
/// assert_eq!(Dec19x19::MIN.saturating_div(Dec19x19!(-1)), Dec19x19::MAX);
/// ```
impl SaturatingDiv for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn saturating_div(self, rhs: Self) -> Self {
        self.checked_div(rhs).unwrap_or_else(||
            if self.signum_i128() * rhs.signum_i128() >= 0 { Self::MAX } else { Self::MIN },
        )
    }
}

impl DivAssign for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn div_assign(&mut self, rhs: Self) {
        *self = *self / rhs;
    }
}

impl_op_for_refs!(Div::div);

// =============
// === Trunc ===
// =============

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::trunc_to] {
///     (Dec19x19::MAX, 0) => Dec19x19::MAX_INT,
///     (Dec19x19!( 3.9), 0) => Dec19x19!( 3.0),
///     (Dec19x19!( 3.1), 0) => Dec19x19!( 3.0),
///     (Dec19x19!( 3.0), 0) => Dec19x19!( 3.0),
///     (Dec19x19!(-3.9), 0) => Dec19x19!(-3.0),
///     (Dec19x19!(-3.1), 0) => Dec19x19!(-3.0),
///     (Dec19x19!(-3.0), 0) => Dec19x19!(-3.0),
///     (Dec19x19::MIN, 0) => Dec19x19::MIN_INT,
///
///     // Border `to` values.
///     (Dec19x19::MAX,  18) => Dec19x19!(17_014_118_346_046_923_173.168_730_371_588_410_572),
///     (Dec19x19::MAX,  19) => Dec19x19!(17_014_118_346_046_923_173.168_730_371_588_410_572_7),
///     (Dec19x19::MAX,  99) => Dec19x19!(17_014_118_346_046_923_173.168_730_371_588_410_572_7),
///     (Dec19x19::MAX, -18) => Dec19x19!(17_000_000_000_000_000_000),
///     (Dec19x19::MAX, -19) => Dec19x19!(10_000_000_000_000_000_000),
///     (Dec19x19::MAX, -99) => Dec19x19!(10_000_000_000_000_000_000),
/// });
/// ```
impl Dec19x19 {
    #[track_caller]
    #[inline(always)]
    const fn trunc_10_19(self) -> Self {
        let q = div_u128_by_10_19(self.repr.unsigned_abs());
        let abs = (q as u128) * FRAC_SCALE_U128;
        let repr = if self.repr < 0 { -(abs as i128) } else { abs as i128 };
        Self { repr }
    }

    #[track_caller]
    #[inline(always)]
    const fn trunc_idx(self, idx: usize) -> Self {
        if idx == 0 {
            return self;
        }
        let scale = crate::i128_ops::POW10[idx] as u128;
        let q = crate::i128_ops::div_u128_by_pow10(self.repr.unsigned_abs(), idx);
        let abs = q * scale;
        let repr = if self.repr < 0 { -(abs as i128) } else { abs as i128 };
        Self { repr }
    }
}

const_impl!{ impl Trunc for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn trunc(self) -> Self {
        self.trunc_10_19()
    }
}}

const_impl!{ impl TruncTo for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn trunc_to(self, digits: i64) -> Self {
        let idx = crate::i128_ops::scale_index_for(digits);
        self.trunc_idx(idx)
    }
}}

// =============
// === Floor ===
// =============

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::floor_to] {
///     (Dec19x19::MAX,     0) => Dec19x19::MAX_INT,
///     (Dec19x19!(3.9),    0) => Dec19x19!(3.0),
///     (Dec19x19!(3.1),    0) => Dec19x19!(3.0),
///     (Dec19x19!(3.0),    0) => Dec19x19!(3.0),
///     (Dec19x19!(-3.9),   0) => Dec19x19!(-4.0),
///     (Dec19x19!(-3.1),   0) => Dec19x19!(-4.0),
///     (Dec19x19!(-3.0),   0) => Dec19x19!(-3.0),
///     (Dec19x19::MIN_INT, 0) => Dec19x19::MIN_INT,
///
///     // No flooring below MIN_INT
///     ((Dec19x19::MIN_INT + Dec19x19::SMALLEST_STEP), 0) => Dec19x19::MIN_INT,
///     ((Dec19x19::MIN_INT - Dec19x19::SMALLEST_STEP), 0) => Dec19x19::MIN_INT - Dec19x19::SMALLEST_STEP,
///     (Dec19x19::MIN, 0) => Dec19x19::MIN,
///
///     // Border `to` values.
///     (Dec19x19::MAX,  18) => Dec19x19!(17_014_118_346_046_923_173.168_730_371_588_410_572),
///     (Dec19x19::MAX,  19) => Dec19x19!(17_014_118_346_046_923_173.168_730_371_588_410_572_7),
///     (Dec19x19::MAX,  99) => Dec19x19!(17_014_118_346_046_923_173.168_730_371_588_410_572_7),
///     (Dec19x19::MAX, -18) => Dec19x19!(17_000_000_000_000_000_000),
///     (Dec19x19::MAX, -19) => Dec19x19!(10_000_000_000_000_000_000),
///     (Dec19x19::MAX, -99) => Dec19x19!(10_000_000_000_000_000_000),
/// });
/// ```
impl Dec19x19 {
    #[track_caller]
    #[inline(always)]
    const fn floor_10_19(self) -> Self {
        let ua = self.repr.unsigned_abs();
        let q = div_u128_by_10_19(ua);
        let abs = (q as u128) * FRAC_SCALE_U128;
        let is_negative = self.repr < 0;
        let sub_one = (abs != ua) & is_negative;
        let abs_adj = abs + if sub_one { FRAC_SCALE_U128 } else { 0 };
        let repr = if is_negative {
            if (abs_adj as i128) < 0 { self.repr } else { -(abs_adj as i128) }
        } else {
            abs as i128
        };
        Self { repr }
    }

    #[track_caller]
    #[inline(always)]
    const fn floor_idx(self, idx: usize) -> Self {
        if idx == 0 {
            return self;
        }
        let scale = crate::i128_ops::POW10[idx] as u128;
        let ua = self.repr.unsigned_abs();
        let q = crate::i128_ops::div_u128_by_pow10(ua, idx);
        let abs = q * scale;
        let is_negative = self.repr < 0;
        let sub_one = (abs != ua) & is_negative;
        let abs_adj = abs + if sub_one { scale } else { 0 };
        let repr = if is_negative {
            if (abs_adj as i128) < 0 { self.repr } else { -(abs_adj as i128) }
        } else {
            abs as i128
        };
        Self { repr }
    }
}

const_impl!{ impl Floor for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn floor(self) -> Self {
        self.floor_10_19()
    }
}}

const_impl!{ impl FloorTo for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn floor_to(self, digits: i64) -> Self {
        let idx = crate::i128_ops::scale_index_for(digits);
        self.floor_idx(idx)
    }
}}

// ============
// === Ceil ===
// ============

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::ceil_to] {
///     (Dec19x19::MAX,   0) => Dec19x19::MAX,
///     (Dec19x19!( 3.9), 0) => Dec19x19!( 4.0),
///     (Dec19x19!( 3.1), 0) => Dec19x19!( 4.0),
///     (Dec19x19!( 3.0), 0) => Dec19x19!( 3.0),
///     (Dec19x19!(-3.9), 0) => Dec19x19!(-3.0),
///     (Dec19x19!(-3.1), 0) => Dec19x19!(-3.0),
///     (Dec19x19!(-3.0), 0) => Dec19x19!(-3.0),
///     (Dec19x19::MIN,   0) => Dec19x19::MIN_INT,
///
///     // No ceiling above MAX_INT
///     ((Dec19x19::MAX - Dec19x19::SMALLEST_STEP), 0) => Dec19x19::MAX - Dec19x19::SMALLEST_STEP,
///     (Dec19x19::MAX_INT, 0) => Dec19x19::MAX_INT,
///     ((Dec19x19::MAX_INT - Dec19x19::SMALLEST_STEP), 0) => Dec19x19::MAX_INT,
///     ((Dec19x19::MAX_INT + Dec19x19::SMALLEST_STEP), 0) => Dec19x19::MAX_INT + Dec19x19::SMALLEST_STEP,
///
///     // Border `to` values.
///     (Dec19x19::MIN,  18) => Dec19x19!(-17_014_118_346_046_923_173.168_730_371_588_410_572),
///     (Dec19x19::MIN,  19) => Dec19x19!(-17_014_118_346_046_923_173.168_730_371_588_410_572_8),
///     (Dec19x19::MIN,  99) => Dec19x19!(-17_014_118_346_046_923_173.168_730_371_588_410_572_8),
///     (Dec19x19::MIN, -18) => Dec19x19!(-17_000_000_000_000_000_000),
///     (Dec19x19::MIN, -19) => Dec19x19!(-10_000_000_000_000_000_000),
///     (Dec19x19::MIN, -99) => Dec19x19!(-10_000_000_000_000_000_000),
/// });
/// ```
impl Dec19x19 {
    #[track_caller]
    #[inline(always)]
    const fn ceil_10_19(self) -> Self {
        let ua = self.repr.unsigned_abs();
        let q = div_u128_by_10_19(ua);
        let abs = (q as u128) * FRAC_SCALE_U128;
        let is_positive = self.repr > 0;
        let add_one = (abs != ua) & is_positive;
        let abs_adj = abs + if add_one { FRAC_SCALE_U128 } else { 0 };
        let repr = if self.repr < 0 {
            -(abs as i128)
        } else if (abs_adj as i128) < 0 {
            self.repr
        } else {
            abs_adj as i128
        };
        Self { repr }
    }

    #[track_caller]
    #[inline(always)]
    const fn ceil_idx(self, idx: usize) -> Self {
        if idx == 0 {
            return self;
        }
        let scale = crate::i128_ops::POW10[idx] as u128;
        let ua = self.repr.unsigned_abs();
        let q = crate::i128_ops::div_u128_by_pow10(ua, idx);
        let abs = q * scale;
        let is_positive = self.repr > 0;
        let add_one = (abs != ua) & is_positive;
        let abs_adj = abs + if add_one { scale } else { 0 };
        let repr = if self.repr < 0 {
            -(abs as i128)
        } else if (abs_adj as i128) < 0 {
            self.repr
        } else {
            abs_adj as i128
        };
        Self { repr }
    }
}

const_impl!{ impl Ceil for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn ceil(self) -> Self {
        self.ceil_10_19()
    }
}}

const_impl!{ impl CeilTo for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn ceil_to(self, digits: i64) -> Self {
        let idx = crate::i128_ops::scale_index_for(digits);
        self.ceil_idx(idx)
    }
}}

// =============
// === Round ===
// =============

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::round_to] {
///     (Dec19x19!(3.9),  0) => Dec19x19!(4.0),
///     (Dec19x19!(3.6),  0) => Dec19x19!(4.0),
///     (Dec19x19!(3.5),  0) => Dec19x19!(4.0),
///     (Dec19x19!(3.4),  0) => Dec19x19!(3.0),
///     (Dec19x19!(3.0),  0) => Dec19x19!(3.0),
///     (Dec19x19!(-3.9), 0) => Dec19x19!(-4.0),
///     (Dec19x19!(-3.6), 0) => Dec19x19!(-4.0),
///     (Dec19x19!(-3.5), 0) => Dec19x19!(-4.0),
///     (Dec19x19!(-3.4), 0) => Dec19x19!(-3.0),
///     (Dec19x19!(-3.0), 0) => Dec19x19!(-3.0),
///
///     (Dec19x19!(0.39),  1) => Dec19x19!(0.4),
///     (Dec19x19!(0.36),  1) => Dec19x19!(0.4),
///     (Dec19x19!(0.35),  1) => Dec19x19!(0.4),
///     (Dec19x19!(0.34),  1) => Dec19x19!(0.3),
///     (Dec19x19!(0.30),  1) => Dec19x19!(0.3),
///     (Dec19x19!(-0.39), 1) => Dec19x19!(-0.4),
///     (Dec19x19!(-0.36), 1) => Dec19x19!(-0.4),
///     (Dec19x19!(-0.35), 1) => Dec19x19!(-0.4),
///     (Dec19x19!(-0.34), 1) => Dec19x19!(-0.3),
///     (Dec19x19!(-0.30), 1) => Dec19x19!(-0.3),
///
///     (Dec19x19!(39.0),  -1) => Dec19x19!(40),
///     (Dec19x19!(36.0),  -1) => Dec19x19!(40),
///     (Dec19x19!(35.0),  -1) => Dec19x19!(40),
///     (Dec19x19!(34.0),  -1) => Dec19x19!(30),
///     (Dec19x19!(30.0),  -1) => Dec19x19!(30),
///     (Dec19x19!(-39.0), -1) => Dec19x19!(-40),
///     (Dec19x19!(-36.0), -1) => Dec19x19!(-40),
///     (Dec19x19!(-35.0), -1) => Dec19x19!(-40),
///     (Dec19x19!(-34.0), -1) => Dec19x19!(-30),
///     (Dec19x19!(-30.0), -1) => Dec19x19!(-30),
///
///     // Possible to round values up.
///     ((Dec19x19::MAX - Dec19x19!(1)), 0) => Dec19x19::MAX_INT - Dec19x19!(1),
///     ((Dec19x19::MAX - Dec19x19!(1)), 1) => Dec19x19!(17_014_118_346_046_923_172.2),
///     ((Dec19x19::MAX - Dec19x19!(1)), 2) => Dec19x19!(17_014_118_346_046_923_172.17),
///     ((Dec19x19::MAX - Dec19x19!(1)), 3) => Dec19x19!(17_014_118_346_046_923_172.169),
///
///     // Impossible to round values up.
///     (Dec19x19::MAX, 0) => Dec19x19::MAX_INT,
///     (Dec19x19::MAX, 1) => Dec19x19!(17_014_118_346_046_923_173.1),
///     (Dec19x19::MAX, 2) => Dec19x19!(17_014_118_346_046_923_173.16),
///     (Dec19x19::MAX, 3) => Dec19x19!(17_014_118_346_046_923_173.168),
///
///     // Possible to round values down.
///     ((Dec19x19::MIN + Dec19x19!(1)), 0) => Dec19x19::MIN_INT + Dec19x19!(1),
///     ((Dec19x19::MIN + Dec19x19!(1)), 1) => Dec19x19!(-17_014_118_346_046_923_172.2),
///     ((Dec19x19::MIN + Dec19x19!(1)), 2) => Dec19x19!(-17_014_118_346_046_923_172.17),
///     ((Dec19x19::MIN + Dec19x19!(1)), 3) => Dec19x19!(-17_014_118_346_046_923_172.169),
///
///     // Impossible to round values down.
///     (Dec19x19::MIN, 0) => Dec19x19::MIN_INT,
///     (Dec19x19::MIN, 1) => Dec19x19!(-17_014_118_346_046_923_173.1),
///     (Dec19x19::MIN, 2) => Dec19x19!(-17_014_118_346_046_923_173.16),
///     (Dec19x19::MIN, 3) => Dec19x19!(-17_014_118_346_046_923_173.168),
///
///     // Rounding at the border of precision.
///     (Dec19x19!(1.123_456_789_012_345_678_0), 19) => Dec19x19!(1.123_456_789_012_345_678_0),
///     (Dec19x19!(1.123_456_789_012_345_678_4), 19) => Dec19x19!(1.123_456_789_012_345_678_4),
///     (Dec19x19!(1.123_456_789_012_345_678_5), 19) => Dec19x19!(1.123_456_789_012_345_678_5),
///     (Dec19x19!(1.123_456_789_012_345_678_6), 19) => Dec19x19!(1.123_456_789_012_345_678_6),
///     (Dec19x19!(1.123_456_789_012_345_678_9), 19) => Dec19x19!(1.123_456_789_012_345_678_9),
///     (Dec19x19!(1.123_456_789_012_345_678_0), 18) => Dec19x19!(1.123_456_789_012_345_678),
///     (Dec19x19!(1.123_456_789_012_345_678_4), 18) => Dec19x19!(1.123_456_789_012_345_678),
///     (Dec19x19!(1.123_456_789_012_345_678_5), 18) => Dec19x19!(1.123_456_789_012_345_679),
///     (Dec19x19!(1.123_456_789_012_345_678_6), 18) => Dec19x19!(1.123_456_789_012_345_679),
///     (Dec19x19!(1.123_456_789_012_345_678_9), 18) => Dec19x19!(1.123_456_789_012_345_679),
///
///     (Dec19x19::MAX,  18) => Dec19x19!(17_014_118_346_046_923_173.168_730_371_588_410_572),
///     (Dec19x19::MAX,  19) => Dec19x19!(17_014_118_346_046_923_173.168_730_371_588_410_572_7),
///     (Dec19x19::MAX,  99) => Dec19x19!(17_014_118_346_046_923_173.168_730_371_588_410_572_7),
///     (Dec19x19::MAX, -18) => Dec19x19!(17_000_000_000_000_000_000),
///     (Dec19x19::MAX, -19) => Dec19x19!(10_000_000_000_000_000_000),
///     (Dec19x19::MAX, -99) => Dec19x19!(10_000_000_000_000_000_000),
/// });
/// ```
///
/// # Validation
///
/// Note that the rounding here behaves slightly differently than `BigDecimal` crate. It might
/// fail if we change the scope or seed.
/// [Bug report](https://github.com/akubera/bigdecimal-rs/issues/149).
/// ```
/// // # use fixed_num::*;
/// // # use validator::*;
/// // for i in -7 ..= 7 {
/// //     fuzzy::<Dec19x19, BigDecimal>(Series::new(0..=19, 0..=19), Series::new(0..=19, 0..=19),
/// //         |(f1, b1), (f2, b2)| should_eq(f1.round_to(i), b1.round(i))
/// //     );
/// // }
/// ```
impl Dec19x19 {
    #[track_caller]
    #[inline(always)]
    const fn round_10_19(self) -> Self {
        let sign = self.repr >> 127; // 0 for +, -1 for -
        let bias = (FRAC_SCALE_I128_HALF ^ sign) - sign; // HALF or -HALF without branches
        let t = if let Some(v) = self.repr.checked_add(bias) {
            v
        } else {
            self.repr
        };
        let q = div_u128_by_10_19(t.unsigned_abs());
        let abs = (q as u128) * FRAC_SCALE_U128;
        let repr = if t < 0 { -(abs as i128) } else { abs as i128 };
        Self { repr }
    }

    #[track_caller]
    #[inline(always)]
    const fn round_idx(self, idx: usize) -> Self {
        if idx == 0 {
            return self;
        }
        let scale_i = crate::i128_ops::POW10[idx];
        let scale_half = scale_i >> 1;
        let sign = self.repr >> 127;
        let bias = (scale_half ^ sign) - sign;
        let t = if let Some(v) = self.repr.checked_add(bias) {
            v
        } else {
            self.repr
        };
        let q = crate::i128_ops::div_u128_by_pow10(t.unsigned_abs(), idx);
        let abs = q * (scale_i as u128);
        let repr = if t < 0 { -(abs as i128) } else { abs as i128 };
        Self { repr }
    }
}

const_impl!{ impl Round for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn round(self) -> Self {
        self.round_10_19()
    }
}}

const_impl!{ impl RoundTo for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn round_to(self, digits: i64) -> Self {
        let idx = crate::i128_ops::scale_index_for(digits);
        self.round_idx(idx)
    }
}}

// ============
// === Sqrt ===
// ============

/// Exact 192-bit square `(sq2, sq1, sq0)` of `s < 2^96`.
#[inline(always)]
const fn sq_u96(s: u128) -> (u64, u64, u64) {
    let s0 = s as u64 as u128;
    let s1 = (s >> 64) as u64 as u128;
    let p00 = s0 * s0;
    let p01_doubled = (s0 * s1) << 1;
    let p11 = s1 * s1;
    let mid = (p00 >> 64) + (p01_doubled as u64 as u128);
    let hi = p11 + (p01_doubled >> 64) + (mid >> 64);
    (hi as u64, mid as u64, p00 as u64)
}

/// Computes `|a - b|` for two 192-bit unsigned integers along with `a < b`.
#[inline(always)]
fn abs_diff_u192(a: (u64, u64, u64), b: (u64, u64, u64)) -> (bool, u64, u64, u64) {
    let neg = a < b;
    let (hi_op, lo_op) = if neg { (b, a) } else { (a, b) };
    let hi_lo = ((hi_op.1 as u128) << 64) | (hi_op.2 as u128);
    let lo_lo = ((lo_op.1 as u128) << 64) | (lo_op.2 as u128);
    let (diff_lo, borrow) = hi_lo.overflowing_sub(lo_lo);
    let diff2 = hi_op.0 - lo_op.0 - (borrow as u64);
    (neg, diff2, (diff_lo >> 64) as u64, diff_lo as u64)
}

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::unchecked_sqrt, Dec19x19::checked_sqrt] {
///     (Dec19x19!(0)) => Dec19x19!(0),
///     (Dec19x19::MAX) => Dec19x19!(4_124_817_371.235_594_858_790_322_117_5),
///     (-Dec19x19::SMALLEST_STEP) => FAIL,
/// });
/// // Precision test.
/// assert_eq!(Dec19x19!(1e-18).unchecked_sqrt() * Dec19x19!(1e-18).unchecked_sqrt(), Dec19x19!(1e-18));
/// ```
///
/// # Validation
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// fuzzy1::<Dec19x19, BigDecimal>(Series::new(0..=19, 0..=19),
///     |f1, b1| should_eq(f1.abs().unchecked_sqrt(), b1.abs().sqrt().unwrap())
/// );
/// ```
impl UncheckedSqrt for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn unchecked_sqrt(self) -> Self {
        assert!(self.repr >= 0, "sqrt: negative number");
        if self.repr == 0 {
            return Self::from_repr(0);
        }
        // Compute N = repr * 10^19 (64..=191 bits).
        let (x2, x1, x0) = mul_u128_by_u64(self.repr as u128, FRAC_SCALE_U64);

        // Extract top 51-52 bits of N with an even bit-shift `shift = 2 * k` (in 12..=140).
        // `top` lies in [2^50, 2^52), so `top as i64 as f64` is exact in a single instruction.
        let bits = if x2 != 0 {
            192 - x2.leading_zeros()
        } else if x1 != 0 {
            128 - x1.leading_zeros()
        } else {
            64 - x0.leading_zeros()
        };
        let shift = (bits - 51) & !1;
        let k = shift >> 1;
        let top: u64 = if shift >= 128 {
            x2 >> (shift - 128)
        } else if shift >= 64 {
            let s = shift - 64;
            if s == 0 { x1 } else { (x2 << (64 - s)) | (x1 >> s) }
        } else {
            (x1 << (64 - shift)) | (x0 >> shift)
        };

        // 53-bit seed from hardware f64 sqrt (all conversions use signed i64 <-> f64).
        let root_f = (top as i64 as f64).sqrt();
        let inv_2root = 0.5 / root_f;
        let r53 = (root_f * ((1u64 << 27) as f64)) as i64 as u64;
        let s0: u128 = if k >= 27 {
            (r53 as u128) << (k - 27)
        } else {
            (r53 >> (27 - k)) as u128
        };

        // Refine using exact 192-bit residual `N - s0^2` and f64 reciprocal (zero integer divs).
        let (rem_neg, r2, r1, r0) = abs_diff_u192((x2, x1, x0), sq_u96(s0));
        // |rem| < 2^(2k + 3), so shifting right by rshift = max(0, 2k - 58) <= 82 fits in i64.
        let rshift = (2 * k).saturating_sub(58);
        let rem_scaled: u64 = if rshift >= 64 {
            let s = rshift - 64;
            if s == 0 { r1 } else { (r2 << (64 - s)) | (r1 >> s) }
        } else if rshift == 0 {
            r0
        } else {
            (r1 << (64 - rshift)) | (r0 >> rshift)
        };
        let exp_adj = (rshift as i64 - k as i64) << 52;
        let inv_scaled = f64::from_bits(inv_2root.to_bits().wrapping_add(exp_adj as u64));
        let delta = ((rem_scaled as i64 as f64) * inv_scaled) as i64 as u128;
        let mut s = if rem_neg { s0.saturating_sub(delta) } else { s0 + delta };

        // Enforce exactness `s^2 <= N < (s + 1)^2` via one 96-bit square (at most 1 adjustment).
        let (mut sq2, mut sq1, mut sq0) = sq_u96(s);
        while (sq2, sq1, sq0) > (x2, x1, x0) {
            let dec = (s << 1) - 1;
            s -= 1;
            let (lo, borrow) = (((sq1 as u128) << 64) | (sq0 as u128)).overflowing_sub(dec);
            sq2 -= borrow as u64;
            sq1 = (lo >> 64) as u64;
            sq0 = lo as u64;
        }
        loop {
            let inc = (s << 1) + 1;
            let (lo, carry) = (((sq1 as u128) << 64) | (sq0 as u128)).overflowing_add(inc);
            let nsq2 = sq2 + (carry as u64);
            let nsq1 = (lo >> 64) as u64;
            let nsq0 = lo as u64;
            if (nsq2, nsq1, nsq0) <= (x2, x1, x0) {
                s += 1;
                sq2 = nsq2;
                sq1 = nsq1;
                sq0 = nsq0;
            } else {
                break;
            }
        }
        Self::from_repr(s as i128)
    }
}

impl CheckedSqrt for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn checked_sqrt(self) -> Option<Self> {
        if self.repr < 0 {
            None
        } else {
            Some(self.unchecked_sqrt())
        }
    }
}

// ==================
// === Log10Floor ===
// ==================

const_impl!{
/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::unchecked_log10_floor, Dec19x19::checked_log10_floor] {
///     (Dec19x19::MAX)   => Dec19x19!(19),
///     (Dec19x19!(10.1)) => Dec19x19!(1),
///     (Dec19x19!(10.0)) => Dec19x19!(1),
///     (Dec19x19!(9.99)) => Dec19x19!(0),
///     (Dec19x19!(1.17)) => Dec19x19!(0),
///     (Dec19x19!(1.0))  => Dec19x19!(0),
///     (Dec19x19!(0.9))  => Dec19x19!(-1),
///     (Dec19x19!(0.11)) => Dec19x19!(-1),
///     (Dec19x19!(0.1))  => Dec19x19!(-1),
///     (Dec19x19!(0.09)) => Dec19x19!(-2),
///     (-Dec19x19::SMALLEST_STEP) => FAIL,
/// });
/// ```
impl UncheckedLog10Floor for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn unchecked_log10_floor(self) -> Self {
        assert!(self.repr > 0);
        // log10(repr / 10^19) = digit_count - 1 - 19
        Self::from_i32(crate::i128_ops::digit_count(self.repr) - 20)
    }
}}

const_impl!{ impl CheckedLog10Floor for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn checked_log10_floor(self) -> Option<Self> {
        if self.repr >= 0 {
            Some(self.unchecked_log10_floor())
        } else {
            None
        }
    }
}}

// ==========
// === Ln ===
// ==========

// sqrt(2) * 10^19   = 1.4142135623730950488e19
const SQRT2_UP_U128: u128 = 14_142_135_623_730_950_488;
// (10^19 / sqrt(2)) = 7.071067811865475244e18
const SQRT2_DN_U128: u128 =  7_071_067_811_865_475_244;

// Precomputed Granlund-Montgomery reciprocals `(M, s)` for odd `k = 3, 5, ..., 29` in the atanh
// series, exact for all `u_pow < 2^56` (max `u_pow` at k=3 is `< 5.1e16 < 2^56`).
const ATANH_ODD_RECIP: [(u64, u32); 14] = [
    (0xaaaa_aaaa_aaaa_aaab, 1), // k = 3
    (0xcccc_cccc_cccc_cccd, 2), // k = 5
    (0x9249_2492_4924_924a, 2), // k = 7
    (0xe38e_38e3_8e38_e38f, 3), // k = 9
    (0xba2e_8ba2_e8ba_2e8c, 3), // k = 11
    (0x9d89_d89d_89d8_9d8a, 3), // k = 13
    (0x8888_8888_8888_8889, 3), // k = 15
    (0xf0f0_f0f0_f0f0_f0f1, 4), // k = 17
    (0xd794_35e5_0d79_435f, 4), // k = 19
    (0xc30c_30c3_0c30_c30d, 4), // k = 21
    (0xb216_42c8_590b_2165, 4), // k = 23
    (0xa3d7_0a3d_70a3_d70b, 4), // k = 25
    (0x97b4_25ed_097b_425f, 4), // k = 27
    (0x8d3d_cb08_d3dc_b08e, 4), // k = 29
];

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// let trunc = |t: Dec19x19| t.trunc_to(17);
/// check!( [|t| trunc(Dec19x19::unchecked_ln(t)), |t| Dec19x19::checked_ln(t).map(trunc)] {
///     (Dec19x19::MAX) =>  trunc(Dec19x19!(44.280_575_164_226_186_298_3)),
///     (Dec19x19!(10)) =>  trunc(Dec19x19!(2.302_585_092_994_045_684_0)),
///     (Dec19x19!(100)) => trunc(Dec19x19!(4.605_170_185_988_091_367_8)),
///     (Dec19x19!(0.1)) => trunc(Dec19x19!(-2.302_585_092_994_045_683_7)),
///     (Dec19x19!(2.718281828459045239)) => Dec19x19!(1),
///     (-Dec19x19::SMALLEST_STEP) => FAIL,
/// });
/// ```
impl UncheckedLn for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn unchecked_ln(self) -> Self {
        debug_assert!(self.repr > 0);

        // 1) O(1) range-reduce v into [scale/sqrt(2), scale*sqrt(2)] via leading_zeros.
        let mut v = self.repr as u128;
        let exp: i128 = if v > SQRT2_UP_U128 {
            let mut shift = 64 - v.leading_zeros();
            v >>= shift;
            if v > SQRT2_UP_U128 {
                v >>= 1;
                shift += 1;
            }
            shift as i128
        } else if v < SQRT2_DN_U128 {
            let mut shift = v.leading_zeros() - 65;
            v <<= shift;
            if v < SQRT2_DN_U128 {
                v <<= 1;
                shift += 1;
            }
            -(shift as i128)
        } else {
            0
        };

        // 2) atanh substitution: u = (v - scale) / (v + scale), scaled by `scale`.
        // Since v in [7.07e18, 1.414e19], |v - scale| * scale < 4.15e37 < 2^126 and |u| < 2^61.
        let u_neg = v < FRAC_SCALE_U128;
        let num_abs = v.abs_diff(FRAC_SCALE_U128);
        let den = v + FRAC_SCALE_U128;
        let num_scaled = num_abs * FRAC_SCALE_U128;
        let u_abs = div_u192_by_u128(0, (num_scaled >> 64) as u64, num_scaled as u64, den)
            .expect("atanh u fits in u64") as u64;

        // 3) atanh series: ln(v/scale) = 2 * sum_k [ u^(2k+1) / (2k+1) ].
        // All intermediates fit in u64 / u128 with zero i256 or hardware div instructions.
        let mut u_pow = u_abs;
        let mut sum = u_abs;
        let u_abs_128 = u_abs as u128;
        for &(recip, shift) in &ATANH_ODD_RECIP {
            let p1 = div_u128_by_10_19((u_pow as u128) * u_abs_128);
            u_pow = div_u128_by_10_19((p1 as u128) * u_abs_128);
            let term = ((((u_pow as u128) * (recip as u128)) >> 64) as u64) >> shift;
            if term == 0 {
                break;
            }
            sum += term;
        }
        let ln_mant_abs = (sum as i128) << 1;
        let ln_mant = if u_neg { -ln_mant_abs } else { ln_mant_abs };

        // 4) add back exponent * ln(2); |result| <= 44.3 * 10^19 << i128::MAX.
        Self::from_repr(ln_mant + Self::LN_2.repr * exp)
    }
}

impl CheckedLn for Dec19x19 {
    #[track_caller]
    #[inline(always)]
    fn checked_ln(self) -> Option<Self> {
        (self.repr > 0).then(|| self.unchecked_ln())
    }
}

// ===========
// === Pow ===
// ===========

/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// check! ( [Dec19x19::unchecked_pow, Dec19x19::checked_pow] {
///     // Identity and basic powers
///     (Dec19x19!(2), 0_i32) => Dec19x19!(1),
///     (Dec19x19!(2), 1_i32) => Dec19x19!(2),
///     (Dec19x19!(2), 3_i32) => Dec19x19!(8),
///     (Dec19x19!(2), 4_i32) => Dec19x19!(16),
///     (Dec19x19!(2), 5_i32) => Dec19x19!(32),
///     (Dec19x19!(2), 6_i32) => Dec19x19!(64),
///     (Dec19x19!(2), 7_i32) => Dec19x19!(128),
///     (Dec19x19!(2), 8_i32) => Dec19x19!(256),
///     (Dec19x19!(2), 9_i32) => Dec19x19!(512),
///     (Dec19x19!(2), 10_i32) => Dec19x19!(1024),
///     (Dec19x19!(2), 11_i32) => Dec19x19!(2048),
///     (Dec19x19!(2), 12_i32) => Dec19x19!(4096),
///     (Dec19x19!(2), 13_i32) => Dec19x19!(8192),
///     (Dec19x19!(2), 14_i32) => Dec19x19!(16384),
///     (Dec19x19!(2), 15_i32) => Dec19x19!(32768),
///     (Dec19x19!(2), 16_i32) => Dec19x19!(65536),
///
///     // Zero exponent
///     (Dec19x19!(20), 0) => Dec19x19!(1),
///
///     // Negative exponents
///     (Dec19x19!(2), -1_i32) => Dec19x19!(0.5),
///     (Dec19x19!(2), -2_i32) => Dec19x19!(0.25),
///
///     // Fractional bases
///     (Dec19x19!(0.5), 2_i32) => Dec19x19!(0.25),
///     (Dec19x19!(0.5), 3_i32) => Dec19x19!(0.125),
///     (Dec19x19!(0.5), -1_i32) => Dec19x19!(2.0),
///
///     // Fractional result rounding
///     (Dec19x19!(1.1), 2_i32) => Dec19x19!(1.21),
///     (Dec19x19!(1.5), 2_i32) => Dec19x19!(2.25),
///
///     // Larger integer base
///     (Dec19x19!(10), 3_i32) => Dec19x19!(1000),
///
///     (Dec19x19::MAX, -1_i32) => Dec19x19!(0),
///
///     (Dec19x19!(2), 63_i32) => Dec19x19!(9_223_372_036_854_775_808),
///     (Dec19x19!(2), 64) => FAIL,
///
///     (Dec19x19!(0), -1_i32) => FAIL,
///     (Dec19x19::MAX, 2_i32) => FAIL,
///     (Dec19x19::MIN, 2_i32) => FAIL,
/// });
///```
impl UncheckedPow<i32> for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn unchecked_pow(self, exp: i32) -> Self::Output {
        let mut result = Dec19x19!(1);
        let mut base   = if exp >= 0 { self } else { Dec19x19!(1) / self };
        let mut e      = exp.unsigned_abs();
        macro_rules! step {() => {
            let e2 = e / 2;
            let f2 = e % 2;
            if f2 == 1 {
                result *= base;
            }
            e = e2;
        };}
        if e > 0 { step!(); }
        while e > 0 {
            base = base * base;
            step!();
        }
        result
    }
}

impl CheckedPow<i32> for Dec19x19 {
    type Output = Self;
    #[track_caller]
    #[inline(always)]
    fn checked_pow(self, exp: i32) -> Option<Self::Output> {
        let mut result = Dec19x19!(1);
        let mut base   = if exp >= 0 { self } else { Dec19x19!(1) / self };
        let mut e      = exp.unsigned_abs();
        macro_rules! step {() => {
            let e2 = e / 2;
            let f2 = e % 2;
            if f2 == 1 {
                result = result.checked_mul(base)?;
            }
            e = e2;
        };}
        if e > 0 { step!(); }
        while e > 0 {
            base = base.checked_mul(base)?;
            step!();
        }
        Some(result)
    }
}

// =================================
// === Conversions X -> Dec19x19 ===
// =================================

macro_rules! gen_from_x_for_fix128 {
    ($($i:ident),* $(,)?) => { paste! {
        $(
            impl From<$i> for Dec19x19 {
                #[track_caller]
                #[inline(always)]
                fn from(value: $i) -> Self {
                    Self::[<from_ $i>](value)
                }
            }

            impl Dec19x19 {
                #[track_caller]
                #[inline(always)]
                pub const fn [<from_ $i>](value: $i) -> Self {
                    Self { repr: value as i128 * FRAC_SCALE_I128 }
                }
            }
        )*
    }};
}

macro_rules! gen_fn_try_from_x_for_fix128 {
    ($($i:ident),* $(,)?) => { paste! {
        $(
            impl Dec19x19 {
                #[track_caller]
                #[inline(always)]
                pub fn [<try_from_ $i>](value: $i) -> Result<Self, <Self as TryFrom<$i>>::Error> {
                    value.try_into()
                }
            }
        )*
    }};
}

// Creates a new `Dec19x19` from the given `i64` integer, assuming it has no fractional part.
// It is safe, as i64 has at most 19 digits.
gen_from_x_for_fix128! { i64, i32, i16, i8, u32, u16, u8 }
gen_fn_try_from_x_for_fix128!{ i128, u64, u128, f32, f64 }

impl TryFrom<i128> for Dec19x19 {
    type Error = &'static str;
    #[track_caller]
    #[inline(always)]
    fn try_from(value: i128) -> Result<Self, Self::Error> {
        let err = "Overflow: Value too large to store in Dec19x19.";
        let repr = value.checked_mul(FRAC_SCALE_I128).ok_or(err)?;
        Ok(Self { repr })
    }
}

impl TryFrom<u64> for Dec19x19 {
    type Error = &'static str;
    #[track_caller]
    #[inline(always)]
    fn try_from(value: u64) -> Result<Self, Self::Error> {
        (value as i128).try_into()
    }
}

impl TryFrom<u128> for Dec19x19 {
    type Error = &'static str;
    #[track_caller]
    #[inline(always)]
    fn try_from(value: u128) -> Result<Self, Self::Error> {
        let err = "Overflow: Value too large to store in Dec19x19.";
        i128::try_from(value).ok().ok_or(err)?.try_into()
    }
}

impl TryFrom<f64> for Dec19x19 {
    type Error = &'static str;
    #[track_caller]
    #[inline(always)]
    fn try_from(value: f64) -> Result<Self, Self::Error> {
        let err_nan = "Cannot convert NaN or infinite value to Dec19x19.";
        let err_overflow = "Overflow: Value too large to store in Dec19x19.";
        let err_underflow = "Underflow: Value too small to store in Dec19x19.";
        let scaled = value * FRAC_SCALE_I128 as f64;
        let repr_f64 = scaled.round();
        if !repr_f64.is_finite() { return Err(err_nan); }
        if repr_f64 > i128::MAX as f64 { return Err(err_overflow); }
        if repr_f64 < i128::MIN as f64 { return Err(err_underflow); }
        Ok(Self { repr: repr_f64 as i128 })
    }
}

impl TryFrom<f32> for Dec19x19 {
    type Error = &'static str;
    #[track_caller]
    #[inline(always)]
    fn try_from(value: f32) -> Result<Self, Self::Error>  {
        (value as f64).try_into()
    }
}

// =================================
// === Conversions Dec19x19 -> X ===
// =================================

macro_rules! gen_from_fix128_for_x {
    ($($i:ident),* $(,)?) => {
        $(
            impl From<Dec19x19> for $i {
                #[track_caller]
                #[inline(always)]
                #[allow(trivial_numeric_casts)]
                fn from(value: Dec19x19) -> Self {
                    div_i128_by_10_19(value.repr) as Self
                }
            }
        )*
    };
}

macro_rules! gen_fn_from_fix128_for_x {
    ($($i:ident),* $(,)?) => { paste! {
        $(
            impl Dec19x19 {
                #[track_caller]
                #[inline(always)]
                pub fn [<into_ $i>](self) -> $i {
                    self.into()
                }
            }
        )*
    }};
}

gen_from_fix128_for_x! { u64, i128, u128 }
gen_fn_from_fix128_for_x! { u64, i128, u128, f64, f32 }

macro_rules! gen_try_from_fix128_for_x {
    ($($i:ident),* $(,)?) => {
        $(
            impl TryFrom<Dec19x19> for $i {
                type Error = &'static str;
                #[track_caller]
                #[inline(always)]
                fn try_from(value: Dec19x19) -> Result<Self, Self::Error> {
                    let val = div_i128_by_10_19(value.repr);
                    if val > $i::MAX as i128 || val < $i::MIN as i128 {
                        return Err("Overflow: Dec19x19 too large or too small.");
                    }
                    Ok(val as $i)
                }
            }
        )*
    };
}

macro_rules! gen_fn_try_from_fix128_for_x {
    ($($i:ident),* $(,)?) => { paste! {
        $(
            impl Dec19x19 {
                #[track_caller]
                #[inline(always)]
                pub fn [<try_into_ $i>](self) -> Result<$i, <$i as TryFrom<Self>>::Error> {
                    self.try_into()
                }
            }
        )*
    }};
}

gen_try_from_fix128_for_x! { i64, u32, i32, u16, i16, u8, i8 }
gen_fn_try_from_fix128_for_x! { i64, u32, i32, u16, i16, u8, i8 }

impl From<Dec19x19> for f64 {
    #[track_caller]
    #[inline(always)]
    fn from(value: Dec19x19) -> Self {
        let int_i128 = div_i128_by_10_19(value.repr);
        let frac_i128 = value.repr - int_i128 * FRAC_SCALE_I128;
        (int_i128 as Self) + (frac_i128 as Self) / FRAC_SCALE_F64
    }
}

impl From<Dec19x19> for f32 {
    #[track_caller]
    #[inline(always)]
    fn from(value: Dec19x19) -> Self {
        f64::from(value) as Self
    }
}

// ===========================
// === Parsing and Display ===
// ===========================

/// # Tests
///
/// ```
/// # use fixed_num::*;
/// # use validator::*;
/// use std::str::FromStr;
/// assert_eq!(Dec19x19!(17_014_118_346_046_923_173.168_730_371_588_410_572_7).repr, i128::MAX);
/// assert_eq!(Dec19x19!(-17_014_118_346_046_923_173.168_730_371_588_410_572_8).repr, i128::MIN);
/// assert_eq!(Dec19x19!(987e-19), Dec19x19!(0.000_000_000_000_000_098_7));
/// assert_eq!(Dec19x19!(987e-2), Dec19x19!(9.87));
/// assert_eq!(Dec19x19!(987e-1), Dec19x19!(98.7));
/// assert_eq!(Dec19x19!(987e-0), Dec19x19!(987));
/// assert_eq!(Dec19x19!(987e0), Dec19x19!(987));
/// assert_eq!(Dec19x19!(987e+0), Dec19x19!(987));
/// assert_eq!(Dec19x19!(987e+1), Dec19x19!(9_870));
/// assert_eq!(Dec19x19!(987e+2), Dec19x19!(98_700));
/// assert_eq!(Dec19x19!(987e16), Dec19x19!(9_870_000_000_000_000_000));
/// assert_eq!(Dec19x19!(1_000_000_000_000_000e-34), Dec19x19::SMALLEST_STEP);
/// assert_eq!(Dec19x19!(0.000_000_000_000_000e34), Dec19x19!(0));
/// assert!(Dec19x19::from_str("17_014_118_346_046_923_173.168_730_371_588_410_572_8").is_err());
/// assert!(Dec19x19::from_str("-17_014_118_346_046_923_173.168_730_371_588_410_572_9").is_err());
/// assert!(Dec19x19::from_str("987e+17").is_err());
/// assert!(Dec19x19::from_str("987e-20").is_err());
/// ```
impl FromStr for Dec19x19 {
    type Err = ParseDec19x19Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let repr = parse_dec19x19_internal(s)?;
        Ok(Self { repr })
    }
}

impl Dec19x19 {
    pub fn from_str2(s: &str) -> Result<Self, ParseDec19x19Error> {
        let repr = parse_dec19x19_internal2(s)?;
        Ok(Self { repr })
    }
}

impl<'t> TryFrom<&'t str> for Dec19x19 {
    type Error = ParseDec19x19Error;
    fn try_from(s: &'t str) -> Result<Self, Self::Error> {
        Self::from_str(s)
    }
}

impl<'t> TryFrom<&'t String> for Dec19x19 {
    type Error = ParseDec19x19Error;
    fn try_from(s: &'t String) -> Result<Self, Self::Error> {
        Self::from_str(s)
    }
}

impl TryFrom<String> for Dec19x19 {
    type Error = ParseDec19x19Error;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::from_str(&s)
    }
}

impl std::fmt::Display for Dec19x19 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let separator = f.alternate().then_some('_');
        let mut formatter = Formatter {
            separator,
            precision: f.precision(),
            width: f.width(),
            align: f.align(),
            fill: f.fill(),
            sign_plus: f.sign_plus(),
        };
        write!(f, "{}", self.format(&mut formatter))
    }
}

impl std::fmt::Debug for Dec19x19 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

// Tested in README.md.
impl Format for Dec19x19 {
    fn format(&self, f: &mut Formatter) -> String {
        let this = f.precision.map_or(*self, |p| self.round_to(p.min(19) as i64));
        let int_part = this.repr / FRAC_SCALE_I128;
        let frac_part = (this.repr % FRAC_SCALE_I128).abs();

        let mut frac_str = format!("{:0width$}", frac_part, width = FRAC_PLACES as usize)
            .trim_end_matches('0')
            .to_string();

        if let Some(prec) = f.precision {
            if frac_str.len() < prec {
                let zeros_needed = prec - frac_str.len();
                frac_str.push_str(&"0".repeat(zeros_needed));
            }
        }

        let int_str = int_part.abs().to_string();
        let sign_len = 1;
        let int_str_len = int_str.len();
        let int_len = int_str_len + int_str_len / 3;
        let frac_len = frac_str.len() + frac_str.len() / 3;
        let mut result = String::with_capacity(sign_len + int_len + frac_len + 1);
        if this.repr < 0 {
            result.push('-');
        } else if f.sign_plus {
            result.push('+');
        }

        for (i, c) in int_str.chars().enumerate() {
            let j = int_str_len - i;
            if i != 0 && j > 0 && j % 3 == 0 {
                if let Some(sep) = f.separator {
                    result.push(sep);
                }
            }
            result.push(c);
        }

        if !frac_str.is_empty() {
            result.push('.');
            for (i, c) in frac_str.chars().enumerate() {
                if i > 0 && i % 3 == 0 {
                    if let Some(sep) = f.separator {
                        result.push(sep);
                    }
                }
                result.push(c);
            }
        }

        if let Some(width) = f.width {
            let fill = f.fill.to_string();
            let padding = width.saturating_sub(result.len());
            match f.align {
                Some(std::fmt::Alignment::Right) => result.push_str(&fill.repeat(padding)),
                Some(std::fmt::Alignment::Center) => {
                    let left_padding = padding / 2;
                    let right_padding = padding - left_padding;
                    result.insert_str(0, &fill.repeat(left_padding));
                    result.push_str(&fill.repeat(right_padding));
                }
                _ => result.insert_str(0, &fill.repeat(padding)),
            }
        }

        result
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Independent schoolbook exact `(a * b) / 10^19` reference (truncating toward zero)
    /// using long binary division on 256-bit unsigned integers, matching baseline `try_into::<i128>()`
    /// overflow semantics (`mag <= i128::MAX`).
    fn ref_checked_mul(lhs: i128, rhs: i128) -> Option<i128> {
        let neg = (lhs < 0) ^ (rhs < 0);
        let ua = lhs.unsigned_abs();
        let ub = rhs.unsigned_abs();

        // Exact 256-bit product as four u64 limbs (big-endian: [p3, p2, p1, p0]).
        let a0 = ua as u64 as u128;
        let a1 = (ua >> 64) as u64 as u128;
        let b0 = ub as u64 as u128;
        let b1 = (ub >> 64) as u64 as u128;
        let p00 = a0 * b0;
        let p01 = a0 * b1;
        let p10 = a1 * b0;
        let p11 = a1 * b1;
        let mid = (p00 >> 64) + (p01 as u64 as u128) + (p10 as u64 as u128);
        let hi = p11 + (p01 >> 64) + (p10 >> 64) + (mid >> 64);
        let limbs = [(hi >> 64) as u64, hi as u64, mid as u64, p00 as u64];

        // Schoolbook bit-by-bit division of 256-bit integer by 10^19.
        let mut q = [0u64; 4];
        let mut rem: u128 = 0;
        for limb_idx in 0..4 {
            let mut q_limb = 0u64;
            for bit in (0..64).rev() {
                rem = (rem << 1) | (((limbs[limb_idx] >> bit) & 1) as u128);
                if rem >= FRAC_SCALE_U128 {
                    rem -= FRAC_SCALE_U128;
                    q_limb |= 1u64 << bit;
                }
            }
            q[limb_idx] = q_limb;
        }

        if q[0] != 0 || q[1] != 0 {
            return None;
        }
        let mag = ((q[2] as u128) << 64) | (q[3] as u128);
        let mut repr: i128 = mag.try_into().ok()?;
        if neg {
            repr = repr.checked_neg()?;
        }
        Some(repr)
    }

    /// Independent schoolbook exact `(lhs * 10^19) / rhs` reference (truncating toward zero).
    fn ref_checked_div(lhs: i128, rhs: i128) -> Option<i128> {
        if rhs == 0 {
            return None;
        }
        let neg = (lhs < 0) ^ (rhs < 0);
        let ua = lhs.unsigned_abs();
        let ub = rhs.unsigned_abs();
        let limbs: [u64; 3] = mul_u128_by_u64(ua, FRAC_SCALE_U64).into();

        // Bit-by-bit division of 192-bit numerator by 128-bit divisor.
        let mut q_hi = 0u64;
        let mut q_lo = 0u128;
        let mut rem: u128 = 0;
        let mut rem_carry: u128 = 0;
        for (idx, &limb) in limbs.iter().enumerate() {
            for bit in (0..64).rev() {
                let b = ((limb >> bit) & 1) as u128;
                rem_carry = (rem_carry << 1) | (rem >> 127);
                rem = (rem << 1) | b;
                if rem_carry > 0 || rem >= ub {
                    let (new_rem, borrow) = rem.overflowing_sub(ub);
                    rem = new_rem;
                    rem_carry -= borrow as u128;
                    let total_bit = (2 - idx) * 64 + bit;
                    if total_bit >= 128 {
                        q_hi |= 1u64 << (total_bit - 128);
                    } else {
                        q_lo |= 1u128 << total_bit;
                    }
                }
            }
        }
        if q_hi != 0 {
            return None;
        }
        let max_mag = (i128::MAX as u128) + (neg as u128);
        if q_lo > max_mag {
            return None;
        }
        Some(if neg {
            0u128.wrapping_sub(q_lo) as i128
        } else {
            q_lo as i128
        })
    }

    /// Independent exact reference for baseline `unchecked_ln`.
    fn ref_ln(repr: i128) -> i128 {
        assert!(repr > 0);
        let mut v = repr as u128;
        let mut exp = 0i128;
        while v > SQRT2_UP_U128 {
            v /= 2;
            exp += 1;
        }
        while v < SQRT2_DN_U128 {
            v *= 2;
            exp -= 1;
        }
        let u_neg = v < FRAC_SCALE_U128;
        let num_abs = v.abs_diff(FRAC_SCALE_U128);
        let den = v + FRAC_SCALE_U128;
        let u_abs = (num_abs * FRAC_SCALE_U128) / den;
        let mut u_pow = u_abs;
        let mut sum = u_abs;
        let mut k = 1u128;
        loop {
            u_pow = ((u_pow * u_abs) / FRAC_SCALE_U128) * u_abs / FRAC_SCALE_U128;
            k += 2;
            let term = u_pow / k;
            if term == 0 {
                break;
            }
            sum += term;
        }
        let ln_mant = if u_neg {
            -((sum * 2) as i128)
        } else {
            (sum * 2) as i128
        };
        ln_mant + Dec19x19::LN_2.repr * exp
    }

    #[test]
    fn mul_edge_cases_and_overflow_boundaries() {
        let one = Dec19x19!(1);
        let neg_one = Dec19x19!(-1);
        let zero = Dec19x19!(0);
        let step = Dec19x19::SMALLEST_STEP;

        // Exact boundary and sign cases matching baseline try_into::<i128>() semantics.
        let pairs: &[(Dec19x19, Dec19x19)] = &[
            (zero, zero),
            (zero, Dec19x19::MAX),
            (zero, Dec19x19::MIN),
            (Dec19x19::MAX, zero),
            (Dec19x19::MIN, zero),
            (Dec19x19::MAX, one),
            (Dec19x19::MAX, neg_one),
            (Dec19x19::MIN, one),
            (Dec19x19::MIN, neg_one),
            (Dec19x19::MIN + step, one),
            (Dec19x19::MIN + step, neg_one),
            (Dec19x19::MIN, Dec19x19::from_repr(FRAC_SCALE_I128 - 1)),
            (Dec19x19::MIN, Dec19x19::from_repr(-(FRAC_SCALE_I128 - 1))),
            (Dec19x19::MAX, Dec19x19!(2)),
            (Dec19x19::MIN, Dec19x19!(2)),
            (Dec19x19::MAX, Dec19x19!(0.5)),
            (Dec19x19::MIN, Dec19x19!(0.5)),
            (Dec19x19::MIN, Dec19x19!(-0.5)),
            (step, step),
            (-step, step),
            (step, -step),
            (-step, -step),
            // Sub-ULP truncation near 1 ULP boundary.
            (Dec19x19::from_repr(3_162_277_660), Dec19x19::from_repr(3_162_277_660)),
            (Dec19x19::from_repr(-3_162_277_660), Dec19x19::from_repr(3_162_277_660)),
            (Dec19x19::from_repr(3_162_277_661), Dec19x19::from_repr(3_162_277_661)),
            (Dec19x19::from_repr(-3_162_277_661), Dec19x19::from_repr(3_162_277_661)),
            // Integer-RHS modular-inverse fast path: false positives with 19 trailing zero bits
            // that are NOT multiples of 10^19 = 2^19 * 5^19.
            (Dec19x19!(123.456), Dec19x19::from_repr(1i128 << 19)),
            (Dec19x19!(-123.456), Dec19x19::from_repr(-(1i128 << 19))),
            (Dec19x19!(123.456), Dec19x19::from_repr(1i128 << 64)),
            (Dec19x19!(123.456), Dec19x19::from_repr(1i128 << 100)),
            (Dec19x19::MAX_INT, one),
            (Dec19x19::MIN_INT, one),
            (Dec19x19::MIN_INT, neg_one),
            // Exact boundary where ua * ub is just below and just at 2^127 * 10^19.
            (Dec19x19::from_repr(1i128 << 100), Dec19x19::from_repr((1i128 << 27) * 10)),
            (Dec19x19::from_repr(1i128 << 100), Dec19x19::from_repr(FRAC_SCALE_I128 << 27)),
            (Dec19x19::from_repr((1i128 << 100) - 1), Dec19x19::from_repr(FRAC_SCALE_I128 << 27)),
        ];

        for &(a, b) in pairs {
            let expected = ref_checked_mul(a.repr, b.repr).map(Dec19x19::from_repr);
            assert_eq!(a.checked_mul_opt(b), expected, "checked_mul_opt({a}, {b})");
            assert_eq!(a.checked_mul_no_opt(b), expected, "checked_mul_no_opt({a}, {b})");
            if let Some(exp) = expected {
                assert_eq!(a.unchecked_mul_opt(b), exp, "unchecked_mul_opt({a}, {b})");
                assert_eq!(a.unchecked_mul_no_opt(b), exp, "unchecked_mul_no_opt({a}, {b})");
            }
        }
    }

    #[test]
    fn mul_differential_random_and_i256_parity() {
        let mut rng = StdRng::seed_from_u64(0x5eed_cafe_1234_5678);
        for i in 0u64..20_000 {
            let (a, b) = match i % 5 {
                // Full 128-bit random (exercises overflow detection and all p2 ranges)
                0 => (
                    Dec19x19::from_repr(rng.random::<i128>()),
                    Dec19x19::from_repr(rng.random::<i128>()),
                ),
                // Non-overflowing mixed fractional
                1 => (
                    Dec19x19::rand(i, 0..=9, 0..=19),
                    Dec19x19::rand(100_000 + i, 0..=9, 0..=19),
                ),
                // Integer RHS fast path (bf == 0)
                2 => (
                    Dec19x19::rand(i, 0..=9, 0..=19),
                    Dec19x19::rand(200_000 + i, 0..=9, 0),
                ),
                // Near-boundary products around i128::MAX
                3 => {
                    let shift_a = rng.random_range(1u32..127);
                    let shift_b = (127u32 + 63).saturating_sub(shift_a).min(126);
                    let ua = rng.random::<u128>() >> (128 - shift_a);
                    let ub = rng.random::<u128>() >> (128 - shift_b);
                    let sa = if rng.random_bool(0.5) { -(ua as i128) } else { ua as i128 };
                    let sb = if rng.random_bool(0.5) { -(ub as i128) } else { ub as i128 };
                    (Dec19x19::from_repr(sa), Dec19x19::from_repr(sb))
                }
                // Sub-ULP small fractional values
                _ => {
                    let ua = rng.random_range(0i128..FRAC_SCALE_I128);
                    let ub = rng.random_range(0i128..FRAC_SCALE_I128);
                    let sa = if rng.random_bool(0.5) { -ua } else { ua };
                    let sb = if rng.random_bool(0.5) { -ub } else { ub };
                    (Dec19x19::from_repr(sa), Dec19x19::from_repr(sb))
                }
            };

            let expected = ref_checked_mul(a.repr, b.repr).map(Dec19x19::from_repr);
            assert_eq!(a.checked_mul_opt(b), expected, "opt mismatch for {:?} * {:?}", a.repr, b.repr);
            assert_eq!(a.checked_mul_no_opt(b), expected, "no_opt mismatch for {:?} * {:?}", a.repr, b.repr);

            #[cfg(feature = "i256_ethnum")]
            {
                let exact_i256 = (ethnum::I256::new(a.repr) * ethnum::I256::new(b.repr))
                    / ethnum::I256::new(FRAC_SCALE_I128);
                let exact_opt = i128::try_from(exact_i256).ok().and_then(|v| {
                    // Baseline rejects mag == 2^127 even when negative.
                    if v == i128::MIN { None } else { Some(Dec19x19::from_repr(v)) }
                });
                assert_eq!(expected, exact_opt)
            };

            if let Some(exp) = expected {
                assert_eq!(a.unchecked_mul_opt(b), exp);
                assert_eq!(a.unchecked_mul_no_opt(b), exp);
            }
        }
    }

    #[test]
    fn div_edge_cases_and_differential_parity() {
        let one = Dec19x19!(1);
        let neg_one = Dec19x19!(-1);
        let zero = Dec19x19!(0);
        let step = Dec19x19::SMALLEST_STEP;

        let pairs: &[(Dec19x19, Dec19x19)] = &[
            (zero, zero),
            (one, zero),
            (Dec19x19::MIN, zero),
            (zero, one),
            (zero, neg_one),
            (zero, Dec19x19::MIN),
            (Dec19x19::MIN, one),
            (Dec19x19::MIN, neg_one),
            (Dec19x19::MAX, one),
            (Dec19x19::MAX, neg_one),
            (Dec19x19::MIN + step, neg_one),
            (Dec19x19::MAX, step),
            (Dec19x19::MIN, step),
            (step, Dec19x19::MAX),
            (step, Dec19x19::MIN),
            (Dec19x19::MAX, Dec19x19::MAX),
            (Dec19x19::MIN, Dec19x19::MIN),
            (Dec19x19::MAX, Dec19x19::MIN),
            (Dec19x19::MIN, Dec19x19::MAX),
            // 1-limb vs 2-limb divisor boundaries around u64::MAX
            (Dec19x19!(100), Dec19x19::from_repr(u64::MAX as i128)),
            (Dec19x19!(100), Dec19x19::from_repr((u64::MAX as i128) + 1)),
            (Dec19x19::MAX, Dec19x19::from_repr(u64::MAX as i128)),
            (Dec19x19::MAX, Dec19x19::from_repr((u64::MAX as i128) + 1)),
            (Dec19x19::from_repr(1i128 << 63), Dec19x19::from_repr(1i128 << 63)),
            (Dec19x19::from_repr((1i128 << 64) - 1), Dec19x19::from_repr(1i128 << 64)),
        ];

        for &(a, b) in pairs {
            let expected = ref_checked_div(a.repr, b.repr).map(Dec19x19::from_repr);
            assert_eq!(a.checked_div(b), expected, "checked_div({:?}, {:?})", a.repr, b.repr);
            if let Some(exp) = expected {
                assert_eq!(a.unchecked_div(b), exp);
            }
        }

        let mut rng = StdRng::seed_from_u64(0xdead_beef_9876_5432);
        for i in 0u64..10_000 {
            let (a, b) = match i % 4 {
                0 => (
                    Dec19x19::rand(i, 0..=9, 0..=9),
                    Dec19x19::rand(100_000 + i, 0..=9, 0..=9),
                ),
                1 => (
                    Dec19x19::from_repr(rng.random::<i128>()),
                    Dec19x19::from_repr(rng.random::<i128>()),
                ),
                // Small 1-limb divisor
                2 => {
                    let d = rng.random_range(1u64..=u64::MAX) as i128;
                    let d = if rng.random_bool(0.5) { -d } else { d };
                    (Dec19x19::from_repr(rng.random::<i128>()), Dec19x19::from_repr(d))
                }
                // Adversarial 2-limb divisor where top limb equals numerator top limb
                _ => {
                    let a_val = rng.random::<i128>();
                    let (n2, n1, _) = mul_u128_by_u64(a_val.unsigned_abs(), FRAC_SCALE_U64);
                    let d_mag = (((n2.max(1) as u128) << 64) | (n1 as u128).saturating_add(1))
                        .min(i128::MAX as u128);
                    let d_val = if rng.random_bool(0.5) { -(d_mag as i128) } else { d_mag as i128 };
                    (Dec19x19::from_repr(a_val), Dec19x19::from_repr(d_val))
                }
            };
            let expected = ref_checked_div(a.repr, b.repr).map(Dec19x19::from_repr);
            assert_eq!(a.checked_div(b), expected, "div mismatch for {:?} / {:?}", a.repr, b.repr);
            if let Some(exp) = expected {
                assert_eq!(a.unchecked_div(b), exp);
            }
        }
    }

    #[test]
    fn sqrt_exact_isqrt_invariant() {
        assert_eq!(Dec19x19!(0).checked_sqrt(), Some(Dec19x19!(0)));
        assert_eq!((-Dec19x19::SMALLEST_STEP).checked_sqrt(), None);
        assert_eq!(Dec19x19::MIN.checked_sqrt(), None);

        let mut cases = vec![
            1i128,
            2,
            3,
            4,
            9,
            10,
            FRAC_SCALE_I128 - 1,
            FRAC_SCALE_I128,
            FRAC_SCALE_I128 + 1,
            i128::MAX - 1,
            i128::MAX,
        ];
        for b in 1..127 {
            let p = 1i128 << b;
            cases.push(p - 1);
            cases.push(p);
            if p < i128::MAX {
                cases.push(p + 1);
            }
        }
        let mut rng = StdRng::seed_from_u64(0x1111_2222_3333_4444);
        for _ in 0..10_000 {
            let bits = rng.random_range(1u32..=127);
            let mask = if bits == 127 { i128::MAX as u128 } else { (1u128 << bits) - 1 };
            let v = (rng.random::<u128>() & mask).max(1) as i128;
            cases.push(v);
        }

        for r in cases {
            let s = Dec19x19::from_repr(r).unchecked_sqrt().repr as u128;
            let n = mul_u128_by_u64(r as u128, FRAC_SCALE_U64);
            let sq = sq_u96(s);
            let sq_next = sq_u96(s + 1);
            assert!(sq <= n && n < sq_next, "isqrt invariant failed for repr={r}: s={s}");
        }
    }

    #[test]
    fn ln_bit_exact_parity() {
        assert_eq!(Dec19x19!(0).checked_ln(), None);
        assert_eq!((-Dec19x19::SMALLEST_STEP).checked_ln(), None);
        assert_eq!(Dec19x19::MIN.checked_ln(), None);

        let mut cases = vec![
            1i128,
            2,
            3,
            FRAC_SCALE_I128 - 1,
            FRAC_SCALE_I128,
            FRAC_SCALE_I128 + 1,
            (SQRT2_DN_U128 - 1) as i128,
            SQRT2_DN_U128 as i128,
            (SQRT2_DN_U128 + 1) as i128,
            (SQRT2_UP_U128 - 1) as i128,
            SQRT2_UP_U128 as i128,
            (SQRT2_UP_U128 + 1) as i128,
            i128::MAX - 1,
            i128::MAX,
        ];
        for b in 1..127 {
            let p = 1i128 << b;
            cases.push(p - 1);
            cases.push(p);
            if p < i128::MAX {
                cases.push(p + 1);
            }
        }
        let mut rng = StdRng::seed_from_u64(0xaaaa_bbbb_cccc_dddd);
        for _ in 0..5_000 {
            let bits = rng.random_range(1u32..=127);
            let mask = if bits == 127 { i128::MAX as u128 } else { (1u128 << bits) - 1 };
            let v = (rng.random::<u128>() & mask).max(1) as i128;
            cases.push(v);
        }

        for r in cases {
            let got = Dec19x19::from_repr(r).unchecked_ln().repr;
            let expected = ref_ln(r);
            assert_eq!(got, expected, "ln mismatch for repr={r}");
        }
    }

    #[test]
    fn rounding_and_truncation_differential_parity() {
        let mut vals = vec![
            0i128,
            1,
            -1,
            FRAC_SCALE_I128,
            -FRAC_SCALE_I128,
            FRAC_SCALE_I128_HALF,
            -FRAC_SCALE_I128_HALF,
            FRAC_SCALE_I128_HALF - 1,
            -(FRAC_SCALE_I128_HALF - 1),
            i128::MAX,
            i128::MIN,
            Dec19x19::MAX_INT.repr,
            Dec19x19::MAX_INT.repr - 1,
            Dec19x19::MAX_INT.repr + 1,
            Dec19x19::MIN_INT.repr,
            Dec19x19::MIN_INT.repr - 1,
            Dec19x19::MIN_INT.repr + 1,
        ];
        let mut rng = StdRng::seed_from_u64(0x9999_8888_7777_6666);
        for i in 0..2_000 {
            vals.push(Dec19x19::rand(i, 0..=19, 0..=19).repr);
            vals.push(rng.random::<i128>());
        }

        for &r in &vals {
            let d = Dec19x19::from_repr(r);

            // Base scale = 10^19
            assert_eq!(d.trunc().repr, (r / FRAC_SCALE_I128) * FRAC_SCALE_I128);
            let exp_floor = {
                let t = (r / FRAC_SCALE_I128) * FRAC_SCALE_I128;
                if (r % FRAC_SCALE_I128 != 0) && r < 0 {
                    t.checked_sub(FRAC_SCALE_I128).unwrap_or(r)
                } else {
                    t
                }
            };
            assert_eq!(d.floor().repr, exp_floor, "floor({r})");
            let exp_ceil = {
                let t = (r / FRAC_SCALE_I128) * FRAC_SCALE_I128;
                if (r % FRAC_SCALE_I128 != 0) && r > 0 {
                    t.checked_add(FRAC_SCALE_I128).unwrap_or(r)
                } else {
                    t
                }
            };
            assert_eq!(d.ceil().repr, exp_ceil, "ceil({r})");
            let exp_round = {
                let bias = if r < 0 { -FRAC_SCALE_I128_HALF } else { FRAC_SCALE_I128_HALF };
                let q = r.checked_add(bias).map_or(r / FRAC_SCALE_I128, |t| t / FRAC_SCALE_I128);
                q * FRAC_SCALE_I128
            };
            assert_eq!(d.round().repr, exp_round, "round({r})");

            // Check conversions
            assert_eq!(i128::from(d), r / FRAC_SCALE_I128);
        }

        // Check all digits -21..=21 across boundary values and a sample of random values
        for &r in vals.iter().take(200) {
            let d = Dec19x19::from_repr(r);
            for digits in -21..=21 {
                let scale = crate::i128_ops::POW10[crate::i128_ops::scale_index_for(digits)];
                let exp_trunc = (r / scale) * scale;
                assert_eq!(d.trunc_to(digits).repr, exp_trunc, "trunc_to({r}, {digits})");
                let exp_floor = if (r % scale != 0) && r < 0 {
                    exp_trunc.checked_sub(scale).unwrap_or(r)
                } else {
                    exp_trunc
                };
                assert_eq!(d.floor_to(digits).repr, exp_floor, "floor_to({r}, {digits})");
                let exp_ceil = if (r % scale != 0) && r > 0 {
                    exp_trunc.checked_add(scale).unwrap_or(r)
                } else {
                    exp_trunc
                };
                assert_eq!(d.ceil_to(digits).repr, exp_ceil, "ceil_to({r}, {digits})");
                let half = scale / 2;
                let bias = if r < 0 { -half } else { half };
                let exp_round = r.checked_add(bias).map_or(r / scale, |t| t / scale) * scale;
                assert_eq!(d.round_to(digits).repr, exp_round, "round_to({r}, {digits})");
            }
        }
    }
}
