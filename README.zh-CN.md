# bitfieldx

[English](README.md) · 简体中文

用 Rust 结构体描述寄存器或报文头。`#[bitfield]` 将字段打包进一个无符号整数，在编译时检查布局，并生成 `const fn` 读写方法。写入值超出字段范围时，方法返回 `Err`，整个整数保持原样。

生成的代码只依赖 `core`，可用于 `#![no_std]` 项目，无需 `unsafe` 代码。

## 快速开始

在 `Cargo.toml` 中任选一种依赖方式。库尚未发布到 crates.io，使用 Git 依赖需要仓库读取权限。

```toml
[dependencies]
bitfieldx = { git = "https://github.com/xiaowine/bitfieldx.git" }
```

如果调用方和 `bitfieldx` 目录同级，也可以通过本地路径接入。

```toml
[dependencies]
bitfieldx = { path = "../bitfieldx" }
```

第一个字段从最低位开始。下面这个字节中，`mode` 占第 0–2 位，`enabled` 占第 7 位。修改这两个字段时，中间 4 位保持不变。

| 位编号 | 7 | 6–3 | 2–0 |
|---|---|---|---|
| 字段 | `enabled` | `reserved` | `mode` |
| `0x51` | `0` | `1010` | `001` |
| `0xd6` | `1` | `1010` | `110` |

```rust
use bitfieldx::bitfield;

#[bitfield(u8)]
#[derive(Clone, Copy, Default)]
struct Control {
    #[bits(3)]
    mode: u8,
    #[skip(4)]
    reserved: (),
    enabled: bool,
}

fn main() -> Result<(), &'static str> {
    let mut control = Control::from_bits(0x51);
    assert_eq!(control.mode(), 1);
    assert!(!control.enabled());

    control.set_mode(6)?;
    control.set_enabled(true);
    assert_eq!(control.into_bits(), 0xd6);

    assert!(control.set_mode(8).is_err());
    assert_eq!(control.into_bits(), 0xd6);
    Ok(())
}
```

`mode` 的参数类型是 `u8`，但 3 位只能表示 `0..=7`。可以用 `?` 传播写入错误。`enabled` 的所有取值都能用 1 位表示，因此 `set_enabled` 返回 `()`。

## 布局与读写

`#[bitfield(T)]` 适用于具名字段结构体，不支持泛型和 `where` 子句。`T` 可选 `u8`、`u16`、`u32`、`u64` 或 `u128`。字段按声明顺序紧密排列，不自动填充。将 `#[derive(...)]` 放在 `#[bitfield(T)]` 之后，让派生宏作用于生成的 `#[repr(transparent)]` 整数包装类型。

| 声明 | 位数 | 写入方法 |
|---|---:|---|
| `enabled: bool` | 1 | `set_enabled(bool)` |
| `index: u8` | 8 | `set_index(u8)` |
| `#[bits(4)] priority: u8` | 4 | `set_priority(u8)` 检查 `0..=15` |
| `#[bits(12)] length: u16` | 12 | `set_length(u16)` 检查 `0..=4095` |
| `#[skip(3)] reserved: ()` | 3 | 不生成读写方法 |
| `#[bits(2)] state: State` | 2 | `set_state(State)` 检查编码结果 |

- `#[bits(N)]` 只改变字段在布局中占用的位数，读写接口仍使用声明的 Rust 类型。省略时无符号整数占完整位宽。
- `#[skip(N)]` 将保留位计入总宽度。若需要将保留位初始化为零，可从 `from_bits(0)` 或派生的 `Default` 开始构造。
- `N` 必须是正整数字面量。每个字段至多使用一个 `#[bits]` 或 `#[skip]`。字段上的文档注释会传给读取方法。
- 请直接写出基础类型名。宏不解析类型别名，也不支持有符号整数、`usize`、`isize`、浮点数、数组或引用作为原生字段。

### 生成的方法

| 方法 | 行为 |
|---|---|
| `from_bits(bits: T) -> Self` | 包装完整整数，保留所有位，不校验协议语义。 |
| `into_bits(self) -> T` | 消耗包装值并返回完整整数。若需继续使用，可派生 `Clone, Copy`。 |
| `field(&self) -> F` | 按值返回类型为 `F` 的字段。 |
| `set_field(&mut self, value: F)` | 直接写入 `bool` 或全宽无符号整数。 |
| `set_field(&mut self, value: F) -> Result<(), &'static str>` | 写入窄整数或自定义类型前检查编码范围。 |

整数转换方法沿用结构体的可见性，字段读写方法沿用字段的可见性。跨模块使用时给相应字段加 `pub` 或 `pub(crate)`。用 `r#type` 声明关键字字段会生成 `r#type()` 和 `set_type(value)`。

所有字段名必须唯一，包括留空字段。生成的方法名不能互相冲突，也不能与 `from_bits` 或 `into_bits` 重名。调整字段顺序或宽度会改变编码，将全宽整数改为窄字段还会改变写入方法的返回类型。调用方应处理 `Err` 分支，避免依赖错误文本。

## 字节序与非连续字段

先按协议字节序把字节转换为整数，再调用 `from_bits`。第 0 位始终是整数的最低位。下例中 `index` 占第 0–7 位，第 8–14 位保留，`enabled` 占第 15 位。

```rust
use bitfieldx::bitfield;

#[bitfield(u16)]
struct Flags {
    index: u8,
    #[skip(7)]
    reserved: (),
    enabled: bool,
}

let mut flags = Flags::from_bits(u16::from_be_bytes([0xd5, 0x23]));
assert_eq!(flags.index(), 0x23);
assert!(flags.enabled());
flags.set_enabled(false);
flags.set_index(0x42);
assert_eq!(flags.into_bits().to_be_bytes(), [0x55, 0x42]);
```

小端数据使用 `from_le_bytes` 和 `to_le_bytes`。如果一个逻辑值分散在多个区间，按实际位置声明各段，再用普通方法组合。`non_contiguous` 示例将第 0–2 位和第 4–7 位合为一个 7 位数值，保留第 3 位的独立开关。先写可能越界的高位，再写已掩码的低位，可以避免越界时只更新一半。

## 枚举和嵌套位域

自定义字段必须声明 `#[bits(N)]`，并提供可见的固有方法 `const fn from_bits(raw: T) -> Self` 和 `const fn into_bits(self) -> T`。`T` 取能容纳 `N` 位的最小定长无符号整数，例如 3 位用 `u8`，12 位用 `u16`。嵌套位域已生成这两个方法，其底层类型也须匹配。

解码时要处理字段范围内的每一种位组合。枚举可以用 `Unknown` 保留未知编码。读取嵌套位域得到的是独立的值，修改后需要写回外层。

```rust
use bitfieldx::bitfield;

#[derive(Debug, PartialEq)]
enum State {
    Ready,
    Unknown(u8),
}

impl State {
    const fn from_bits(raw: u8) -> Self {
        match raw {
            1 => Self::Ready,
            other => Self::Unknown(other),
        }
    }

    const fn into_bits(self) -> u8 {
        match self {
            Self::Ready => 1,
            Self::Unknown(raw) => raw,
        }
    }
}

#[bitfield(u8)]
struct Status {
    #[bits(2)]
    state: State,
    #[skip(6)]
    reserved: (),
}

#[bitfield(u16)]
struct Packet {
    sequence: u8,
    #[bits(8)]
    status: Status,
}

fn main() -> Result<(), &'static str> {
    let mut packet = Packet::from_bits(0x8307);
    let mut status = packet.status();
    assert_eq!(status.state(), State::Unknown(3));
    assert!(status.set_state(State::Unknown(4)).is_err());
    status.set_state(State::Ready)?;
    packet.set_status(status)?;
    assert_eq!(packet.into_bits(), 0x8107);
    Ok(())
}
```

## 编译诊断与常量求值

| 情况 | 结果 |
|---|---|
| 字段与保留位正好填满底层整数 | 编译通过，无位宽警告。 |
| 高位尚未分配 | 默认警告，未分配的位仍会保留。可用 `#[skip(N)]` 和 `()` 明确预留空间。 |
| 总宽度超出容量或单个字段超出自身类型的位宽 | 编译失败，报错指向超出范围的字段。 |
| 位宽为零、同一字段重复标注布局属性或 `#[skip]` 用于非 `()` 类型 | 编译失败。 |
| 给 4 位字段写入 `16` | 返回 `Err`，所有位保持原样。 |

宏使用英文诊断。未分配高位的警告借助 Rust 的 `deprecated` lint 发出。启用 `deny(deprecated)` 或 `deny(warnings)` 会将其升级为编译错误。

生成的方法均为 `const fn`。常量可以保存 `Err`。如果希望在编译时拒绝越界值，就在常量中断言写入成功。把下例的 `15` 改成 `16` 会在常量求值时触发断言失败。

```rust
use bitfieldx::bitfield;

#[bitfield(u8)]
struct Tag {
    #[bits(4)]
    length: u8,
    #[bits(4)]
    kind: u8,
}

const NAME_TAG: u8 = {
    let mut tag = Tag::from_bits(0);
    assert!(tag.set_kind(2).is_ok());
    assert!(tag.set_length(15).is_ok());
    tag.into_bits()
};
assert_eq!(NAME_TAG, 0x2f);
```

## 运行示例

在仓库根目录运行示例。将 `basic` 换成表中的任一示例名即可，无需传参。

```sh
git clone https://github.com/xiaowine/bitfieldx.git
cd bitfieldx
cargo run --example basic
```

| 示例 | 演示内容 |
|---|---|
| [`basic`](examples/basic.rs) | 写入标志、窄整数和全宽整数，再解码。 |
| [`reserved_bits`](examples/reserved_bits.rs) | 修改保留位两侧的字段。 |
| [`non_contiguous`](examples/non_contiguous.rs) | 组合非连续字段，保留中间的开关。 |
| [`nested`](examples/nested.rs) | 读取嵌套位域，修改后写回。 |
| [`enum_field`](examples/enum_field.rs) | 用枚举保留未知编码。 |
| [`const_eval`](examples/const_eval.rs) | 在编译时构造常量并检查写入结果。 |
| [`overflow`](examples/overflow.rs) | 处理写入越界，验证原始整数保持不变。 |

## 本地验证

本库使用 Rust 2024 edition。`cargo test` 运行布局测试、`no_std` 调用方测试、英文 README 的 Rust 示例和宏文档中的编译失败用例。独立示例使用 `cargo run --example` 分别运行。

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps --open
```
