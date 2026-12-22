# 任意精度浮点库

**[English](README.md) | 简体中文**

[项目文档与数学公式](https://akkaze.github.io/arpfloat/) · [数值表示总览](https://akkaze.github.io/arpfloat/numerics/)

[![Latest Version]][crates.io] [![Docs Badge]][docs]

[Latest Version]: https://img.shields.io/crates/v/arpfloat.svg
[crates.io]: https://crates.io/crates/arpfloat
[Docs Badge]: https://docs.rs/arpfloat/badge.svg
[docs]: https://docs.rs/arpfloat

ARPFloat 实现了任意精度的[浮点](https://en.wikipedia.org/wiki/IEEE_754)数据结构与计算工具。它既可以模拟 FP16、FP32、FP64、FP128 等现有格式，也可以定义新的浮点格式，并扩展到数百位精度执行高准确度计算。

舍入模式是 `Semantics` 的一部分，而不是依赖全局浮点环境。库同时支持：

- IEEE 754 位级导入与导出，包括超过 128 位的位串。
- 具有位宽和有符号性语义的 `Int`，例如 INT4、UINT4、INT32。
- Float×Float、Int×Float 混合精度乘法与融合 FMA。
- 输入、乘积和累加器相互独立的 `Arithmetic` 关联类型。
- 禁用 `std` 特性的 `no_std` 环境，以及启用 `python` 特性的 Python 绑定。

## Rust 示例

### 高精度平方根

```rust
use arpfloat::{Float, FP128};

// 创建 FP128 格式的 5。
let n = Float::from_f64(5.).cast(FP128);

// 使用 Newton-Raphson 迭代求平方根。
let mut x = n.clone();
for _ in 0..20 {
    x += (&n / &x) / 2;
}

println!("fp128: {}", x);
println!("fp64:  {}", x.as_f64());
```

输出：

```console
fp128: 2.2360679774997896964091736687312763
fp64:  2.23606797749979
```

### 显式舍入模式

```rust
use arpfloat::{Float, RoundingMode, FP128};

let x = Float::from_u64(FP128, 1 << 53);
let y = Float::from_f64(1000.0).cast(FP128);
let val = Float::mul_with_rm(&x, &y, RoundingMode::NearestTiesToEven);
```

### 查看内部表示

```rust
use arpfloat::{Float, FP16};

let fp = Float::from_i64(FP16, 15);
fp.dump(); // 输出 FP[+ E=+3 M=11110000000]

let m = fp.get_mantissa();
m.dump(); // 输出 11110000000
```

### 控制类型转换的舍入

```rust
use arpfloat::{Float, RoundingMode, FP16, FP32};

let x = Float::from_u64(FP32, 2649);
let b = x.cast_with_rm(FP16, RoundingMode::Zero);
println!("{}", b); // 输出 2648
```

### 自定义格式与高精度函数

```rust
use arpfloat::{Float, RoundingMode, Semantics};

// 120 位有效精度，10 位指数域。
let sem = Semantics::new(10, 120, RoundingMode::NearestTiesToEven);
let pi = Float::pi(sem);
let x = Float::exp(&pi);
println!("e^pi = {}", x);
```

浮点数还可以转换成逼近其值的[连分数](https://en.wikipedia.org/wiki/Continued_fraction)：

```rust
use arpfloat::{Float, FP256};

let ln = Float::ln2(FP256);
println!("ln(2) = {}", ln);
for i in 1..20 {
    let (p, q) = ln.as_fraction(i);
    println!("{}/{}", p.as_decimal(), q.as_decimal());
}
```

部分输出：

```console
ln(2) = .6931471805599453094172321214581765680755001343602552.....
0/1
1/1
2/3
7/10
9/13
61/88
192/277
253/365
445/642
...
```

更多程序位于 [examples](examples) 目录。

## IEEE 754、整数与混合精度

内部有限非零 Float 统一表示为：

$$
x=(-1)^sM2^e,
$$

其中 $M$ 是任意精度整数。IEEE 规格化和非规格化输入都会转换到该模型；FP128 的位串使用 Python 大整数或 Rust `BigInt`，不会先压缩进本机整数。

整数乘法先计算精确乘积，再按操作数位宽回绕。INT4 的范围是 $[-8,7]$，`IntSemantics(4, signed=False)`（也导出为 `UINT4`）的范围是 $[0,15]$。

纯混合乘法具有显式目标格式，并严格位级等价于该格式下以 `+0` 初始化的 FMA：

$$
\operatorname{mul}_T(a,b)=\mathcal R_T(ab)
=\mathcal R_T(+0+ab).
$$

非融合 MAC 先舍入乘积再执行累加，融合 FMA 只在累加器出口舍入：

$$
\operatorname{MAC}:c'=\mathcal R_C(c+\mathcal R_P(ab)),
\qquad
\operatorname{FMA}:c'=\mathcal R_C(c+ab).
$$

**浮点没有独立的 `SaturationMode`。** 饱和完全由目标 `Semantics` 的 `RoundingMode` 决定：

- `Zero`：双向溢出饱和到 `±max_finite`。
- `Positive` / `Negative`：一个方向进入 Infinity，另一个方向饱和。
- `NearestTiesToEven` / `NearestTiesToAway`：溢出进入 Infinity。

完整位布局、公式和正负溢出示例见[项目文档](https://akkaze.github.io/arpfloat/rounding/)。

## Python 绑定

从源码检出目录安装开发版本：

```bash
pip install -e .
```

### 基础浮点操作

```python
from arpfloat import Float, Semantics, FP16, BF16, FP32, fp64, pi

x = fp64(2.5).cast(FP16)
y = fp64(1.5).cast(FP16)
assert (x + y).to_float64() == 4.0

sem = Semantics(10, 10, "NearestTiesToEven")
assert pi(FP32).to_float64() > 3.14
assert pi(FP16).to_float64() == 3.140625
assert pi(BF16).to_float64() == 3.140625
```

### IEEE 位转换与混合乘法

```python
from arpfloat import (
    FP16, FP32, Float, Int, INT32, Semantics,
    fp64, i4, u4, int_mul, mixed_mul,
)

x = Float.from_ieee754_bits(FP16, 0x3C00)
assert x.to_ieee754_bits() == 0x3C00

# int4 × fp16 → fp32
assert int_mul(i4(-8), fp64(0.75).cast(FP16), FP32).to_float64() == -6.0

# uint4 × fp16 → fp32
assert int_mul(u4(15), fp64(0.75).cast(FP16), FP32).to_float64() == 11.25

# fp16 × fp16 → fp32，无需先转换两个输入
result = mixed_mul(fp64(1.5).cast(FP16), fp64(2.0).cast(FP16), FP32)
assert result.to_float64() == 3.0

# int32 × fp4（E2M1）→ fp32
FP4_E2M1 = Semantics(2, 2, "NearestTiesToEven")
result = int_mul(Int(INT32, 2_000_000_000), fp64(1.5).cast(FP4_E2M1), FP32)
assert result.to_float64() == 3_000_000_000.0
```

`i4(value)` 和 `u4(value)` 分别是 `Int(INT4, value)` 与 `Int(UINT4, value)` 的快捷写法，并保留相同的模回绕行为。

### 实验新的浮点格式

下面的例子定义一种 FP8 格式，并与 NumPy 的 FP32 点积比较：

```python
import numpy as np
from arpfloat import FP32, Semantics, fp64

A0 = np.random.rand(1_000_000)
A1 = np.random.rand(1_000_000)
print("Using fp32 arithmetic    :", np.dot(A0, A1))

# 4 位指数域，3 位显式尾数加 1 位隐含位。
FP8 = Semantics(4, 3 + 1, "NearestTiesToEven")
A0 = [fp64(x).cast(FP8) for x in A0]
A1 = [fp64(x).cast(FP8) for x in A1]

dot = sum(x.cast(FP32) * y.cast(FP32) for x, y in zip(A0, A1))
print("Using fp8/fp32 arithmetic:", dot)
```

## 构建与测试

```bash
cargo test --workspace
cargo run --example four_type_arithmetic
cargo run --example rounding_saturation
python -m unittest discover -s tests -v
mkdocs build --strict
```

Python ABI3 wheel 已在 CPython 3.12、3.13、3.14 和 3.15 上验证。

## 参考资料

代码中引用了以下优秀资料：

- 书籍：
  - *Handbook of Floating-Point Arithmetic*，Jean-Michel Muller 等。
  - *Elementary Functions: Algorithms and Implementation*，Jean-Michel Muller。
  - *Modern Computer Arithmetic*，Brent 与 Zimmermann。
- 论文：
  - *An Accurate Elementary Mathematical Library for the IEEE Floating Point Standard*，Gal 与 Bachels。
  - *How to Print Floating-Point Numbers Accurately*，Steele 与 White。
  - *What Every Computer Scientist Should Know About Floating-Point Arithmetic*，David Goldberg。
  - *Fast Multiple-Precision Evaluation of Elementary Functions*，Richard Brent。
  - *Fast Trigonometric Functions for Arbitrary Precision Number*，Henrik Vestermark。
- 其他优秀实现：APFloat、RYU、libBF、newlib、musl 等。

## 许可证

基于 Apache-2.0 许可发布。
