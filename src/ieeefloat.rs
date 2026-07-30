use super::bigint::BigInt;
use super::float::Category;
use super::{Float, Semantics};

/// IEEE 754 浮点数表示，携带语义信息（精度、指数位宽等）
#[derive(Debug, Clone)]
pub struct IeeeFloat {
    pub sign: bool,
    pub exponent: u64,
    pub mantissa: BigInt,
    pub semantics: Semantics,
}

impl IeeeFloat {
    pub fn is_normal(&self) -> bool {
        let max_exp = (1u64 << self.semantics.exponent) - 1;
        self.exponent > 0 && self.exponent < max_exp
    }

    pub fn is_subnormal(&self) -> bool {
        self.exponent == 0 && !self.mantissa.is_zero()
    }

    pub fn is_inf(&self) -> bool {
        let max_exp = (1u64 << self.semantics.exponent) - 1;
        self.exponent == max_exp && self.mantissa.is_zero()
    }

    pub fn is_nan(&self) -> bool {
        let max_exp = (1u64 << self.semantics.exponent) - 1;
        self.exponent == max_exp && !self.mantissa.is_zero()
    }

    pub fn get_mantissa(&self) -> &BigInt {
        &self.mantissa
    }

    pub fn get_sign(&self) -> bool {
        self.sign
    }

    /// 返回真实指数（符合 IEEE 754 标准）：
    /// - 规格化数：`exponent - bias`
    /// - 非规格化数/零：`emin - 1`（即 `-bias`）
    /// - 无穷/NaN：`0`
    pub fn get_exp(&self) -> i64 {
        let bias = (1 << (self.semantics.exponent - 1)) - 1;
        let emin = 1 - bias;
        if self.exponent == 0 {
            emin - 1
        } else if self.exponent == (1u64 << self.semantics.exponent) - 1 {
            0
        } else {
            (self.exponent as i64) - bias
        }
    }
}

// ========== 与 arpfloat::Float 的相互转换 ==========
impl From<&Float> for IeeeFloat {
    fn from(f: &Float) -> Self {
        let sem = f.get_semantics();
        let precision = sem.precision;
        let exp_bits = sem.exponent;
        let bias = (1 << (exp_bits - 1)) - 1;
        let emin = 1 - bias; // 最小指数 bounds.0

        let sign = f.get_sign();
        let category = f.get_category();

        let hidden = BigInt::one_hot(precision - 1); // 隐含位位置

        match category {
            Category::Zero => IeeeFloat {
                sign,
                exponent: 0,
                mantissa: BigInt::zero(),
                semantics: sem,
            },
            Category::Infinity => IeeeFloat {
                sign,
                exponent: (1u64 << exp_bits) - 1,
                mantissa: BigInt::zero(),
                semantics: sem,
            },
            Category::NaN => IeeeFloat {
                sign,
                exponent: (1u64 << exp_bits) - 1,
                mantissa: BigInt::one(),
                semantics: sem,
            },
            Category::Normal => {
                let real_exp = f.get_exp();
                let mant = f.get_mantissa();

                // 非规格化数：指数为 emin，尾数小于 hidden（隐含位为0）
                if real_exp == emin && mant < hidden {
                    IeeeFloat {
                        sign,
                        exponent: 0,
                        mantissa: mant, // 无隐含位
                        semantics: sem,
                    }
                } else {
                    // 规格化数
                    let exponent = (real_exp + bias) as u64;
                    let mantissa = mant - hidden; // 去掉隐含位
                    IeeeFloat {
                        sign,
                        exponent,
                        mantissa,
                        semantics: sem,
                    }
                }
            }
        }
    }
}

impl From<IeeeFloat> for Float {
    fn from(ieee: IeeeFloat) -> Self {
        let sem = ieee.semantics;
        let precision = sem.precision;
        let exp_bits = sem.exponent;
        let bias = (1 << (exp_bits - 1)) - 1;
        let emin = 1 - bias;
        let max_exp = (1u64 << exp_bits) - 1;

        let sign = ieee.sign;
        let exponent = ieee.exponent;
        let mantissa = ieee.mantissa;

        let hidden = BigInt::one_hot(precision - 1);

        match exponent {
            0 => {
                if mantissa.is_zero() {
                    Float::zero(sem, sign)
                } else {
                    // 非规格化数：真实指数为 emin，尾数不加隐含位
                    Float::raw(sem, sign, emin, mantissa, Category::Normal)
                }
            }
            e if e == max_exp => {
                if mantissa.is_zero() {
                    Float::inf(sem, sign)
                } else {
                    Float::nan(sem, sign)
                }
            }
            _ => {
                // 规格化数
                let real_exp = exponent as i64 - bias;
                let full_mantissa = mantissa + hidden;
                Float::raw(sem, sign, real_exp, full_mantissa, Category::Normal)
            }
        }
    }
}

// ========== 单元测试 ==========
#[cfg(test)]
mod tests {
    use super::super::{FP16, FP32, FP64};
    use super::*;
    use std::vec;

    fn bias_of(sem: Semantics) -> i64 {
        (1 << (sem.exponent - 1)) - 1
    }

    #[test]
    fn test_bias() {
        let sem = FP32;
        let zero = Float::zero(sem, false);
        let ieee = IeeeFloat::from(&zero);
        assert_eq!(bias_of(sem), 127);

        let sem = FP64;
        let zero = Float::zero(sem, false);
        let ieee = IeeeFloat::from(&zero);
        assert_eq!(bias_of(sem), 1023);
    }

    #[test]
    fn test_conversion_roundtrip() {
        let values = vec![
            (3.14159f64, FP32),
            (0.0, FP32),
            (-0.0, FP32),
            (1.0, FP32),
            (1.0e-30, FP32),
            (1.0e38, FP32),
            (f64::INFINITY, FP32),
            (f64::NAN, FP32),
            (2.71828, FP64),
        ];

        for (val, sem) in values {
            let orig = Float::from_f64(val).cast(sem);
            let ieee = IeeeFloat::from(&orig);
            let restored = Float::from(ieee.clone());

            if val.is_nan() {
                assert!(restored.is_nan());
            } else if val.is_infinite() {
                assert!(restored.is_inf());
                // 不进行数值比较，只检查符号（在最后统一检查）
            } else if val == 0.0 {
                assert!(restored.is_zero());
            } else {
                // 有限非零数值，比较相对误差
                let diff = (restored.as_f64() - val).abs();
                let rel = diff / val.abs();
                assert!(
                    rel < 1e-6,
                    "restored: {}, original: {}",
                    restored.as_f64(),
                    val
                );
            }

            // 验证分类方法
            if val.is_infinite() {
                assert!(ieee.is_inf());
            } else if val.is_nan() {
                assert!(ieee.is_nan());
            } else if val == 0.0 {
                assert!(!ieee.is_normal());
                assert!(!ieee.is_subnormal());
            } else {
                let exp = ieee.get_exp();
                let bias = bias_of(sem);
                let emin = 1 - bias;
                if ieee.exponent == 0 {
                    assert!(ieee.is_subnormal());
                    assert_eq!(exp, emin - 1);
                } else {
                    assert!(ieee.is_normal());
                    assert_eq!(exp, ieee.exponent as i64 - bias);
                }
            }

            assert_eq!(ieee.get_sign(), val.is_sign_negative());
        }
    }

    #[test]
    fn test_special_values() {
        let sem = FP32;
        let inf = Float::inf(sem, true);
        let ieee = IeeeFloat::from(&inf);
        assert!(ieee.is_inf());
        assert!(!ieee.is_nan());
        assert!(!ieee.is_normal());
        assert!(!ieee.is_subnormal());
        assert_eq!(ieee.get_exp(), 0);

        let nan = Float::nan(sem, false);
        let ieee = IeeeFloat::from(&nan);
        assert!(ieee.is_nan());
        assert!(!ieee.is_inf());
        assert!(!ieee.is_normal());
        assert!(!ieee.is_subnormal());
        assert_eq!(ieee.get_exp(), 0);

        let zero = Float::zero(sem, true);
        let ieee = IeeeFloat::from(&zero);
        assert!(!ieee.is_normal());
        assert!(!ieee.is_subnormal());
        assert!(!ieee.is_inf());
        assert!(!ieee.is_nan());
        assert_eq!(ieee.exponent, 0);
        assert!(ieee.mantissa.is_zero());
        let bias = bias_of(sem);
        assert_eq!(ieee.get_exp(), 1 - bias - 1);
    }

    #[test]
    fn test_subnormal() {
        let sem = FP32;
        let tiny = Float::from_f64(1.4e-45).cast(sem);
        let ieee = IeeeFloat::from(&tiny);
        assert!(ieee.is_subnormal());
        assert!(!ieee.is_normal());
        assert_eq!(ieee.exponent, 0);
        assert!(!ieee.mantissa.is_zero());
        let bias = bias_of(sem);
        let emin = 1 - bias;
        assert_eq!(ieee.get_exp(), emin - 1);
    }
}
