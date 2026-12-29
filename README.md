# checked-bitfield

`#[bitfield]` 把具名结构体编译成一个整数及其 `const fn` 读写方法。字段按声明顺序从最低位开始排列，适用于控制字、状态标志和协议头。宏在编译主机上运行，生成的代码只使用 `core`，可用于 `#![no_std]` 和禁止 `unsafe` 的调用方。

## 快速开始

本库使用 Rust 2024 edition，尚未发布到 crates.io。有仓库读取权限时，可在调用方的 `Cargo.toml` 中使用 Git 依赖。

```toml
[dependencies]
checked-bitfield = { git = "https://github.com/xiaowine/checked-bitfield.git" }
```

本地开发时，假设调用方和 `checked-bitfield` 两个目录同级，也可以使用路径依赖。

```toml
[dependencies]
checked-bitfield = { path = "../checked-bitfield" }
```

下例将一个字节的低 4 位用作信息码，高 4 位用作长度。将 `#[bitfield]` 放在 `#[derive]` 前，让派生宏作用于生成的整数包装类型。

```rust
use checked_bitfield::bitfield;

#[bitfield(u8)]
#[derive(Clone, Copy, Default)]
struct ServiceHeader {
    #[bits(4)]
    info: u8,
    #[bits(4)]
    length: u8,
}

fn main() -> Result<(), &'static str> {
    let mut header = ServiceHeader::from_bits(0x31);
    assert_eq!((header.info(), header.length()), (1, 3));

    header.set_length(15)?;
    assert_eq!(header.into_bits(), 0xf1);
    assert!(header.set_length(16).is_err());
    assert_eq!(header.into_bits(), 0xf1);

    let mut fresh = ServiceHeader::default();
    fresh.set_info(2)?;
    assert_eq!(fresh.into_bits(), 0x02);
    Ok(())
}
```

## 运行示例

```sh
git clone https://github.com/xiaowine/checked-bitfield.git
cd checked-bitfield
cargo run --example basic
```

每个示例都能独立运行，无需传参。将 `basic` 换成下表中的示例名即可切换。对应源码位于 `examples/` 目录下的同名 `.rs` 文件中。

| 示例名 | 演示内容 |
|---|---|
| `basic` | 按顺序写入布尔值、窄整数和全宽整数，再从原始整数解码 |
| `reserved_bits` | 用 `#[skip(4)]` 保留中间 4 位，分别修改两侧字段 |
| `non_contiguous` | 组合分隔的两段数值，读写时保留中间的独立开关 |
| `nested` | 取出内层位域，修改后写回外层 |
| `enum_field` | 实现枚举与整数的双向转换，保留未知编码 |
| `const_eval` | 在常量求值时构造字段并断言写入成功 |
| `overflow` | 处理超出 4 位范围的值，验证原始整数没有改变 |

## 声明布局

`#[bitfield(T)]` 的 `T` 可选 `u8`、`u16`、`u32`、`u64` 或 `u128`。结构体必须使用具名字段，不支持泛型或 `where` 子句。第一个字段从 bit 0 开始，后续字段紧接前一字段，没有隐式对齐。

| 声明 | 占用位数 | 写入方法 |
|---|---:|---|
| `enabled: bool` | 1 | `set_enabled(bool)` |
| `index: u8` | 8 | `set_index(u8)` |
| `#[bits(4)] priority: u8` | 4 | `set_priority(u8)`，检查 0–15 |
| `#[bits(12)] length: u16` | 12 | `set_length(u16)`，检查 0–4095 |
| `#[skip(3)] reserved: ()` | 3 | 无读写方法 |
| `#[bits(2)] state: State` | 2 | `set_state(State)`，检查编码结果 |

- `#[bits(N)]` 只改变布局宽度，读写接口仍使用声明的字段类型。省略时，无符号整数占自身完整位宽，`bool` 占 1 位。
- `#[skip(N)]` 必须配合 `()` 使用。留空位计入总宽度，读入已有报文后修改其他字段会保留其原值。若协议要求发送时留空位为零，可从 `from_bits(0)` 或派生的 `Default` 开始构造。
- `N` 使用正整数字面量。每个字段至多一个 `bits` 或 `skip`，另可附加文档注释。字段上的注释会传给读取方法。
- 直接使用定长无符号整数名。宏不解析类型别名，也不支持有符号整数、`usize`、`isize`、浮点数、数组或引用作为原生位域字段。

### 生成的接口

结构体使用 `#[repr(transparent)]` 包装 `T`。按需派生 `Copy`、`Default`、`Debug` 等 trait。`Debug` 展示底层包装值。读取各字段时调用同名方法，例如 `header.length()`。

| 方法 | 语义 |
|---|---|
| `from_bits(bits: T) -> Self` | 接收完整整数并保留所有位，不校验协议语义 |
| `into_bits(self) -> T` | 消耗包装值并返回原始整数。需要继续使用该值时可派生 `Clone, Copy` |
| `field(&self) -> F` | 返回字段类型 `F` 的值 |
| `set_field(&mut self, value: F)` | `bool` 和全宽整数直接写入，返回 `()` |
| `set_field(&mut self, value: F) -> Result<(), &'static str>` | 窄整数和自定义类型先检查范围，越界时整个整数保持原样 |

整数转换方法沿用结构体的可见性。字段读写方法沿用该字段的可见性，跨模块调用时要给相应字段加 `pub` 或 `pub(crate)`。所有字段名必须唯一，包括留空字段。生成的方法名不能与 `from_bits`、`into_bits` 或其他字段的读写方法冲突。用 `r#type` 声明关键字字段时，读取方法为 `r#type()`，写入方法为 `set_type(value)`。

位宽和字段顺序决定原始编码。修改公开结构的布局前应核对既有数据的兼容性。将全宽整数改为窄字段还会改变 setter 的返回类型。错误字符串用于展示，调用方应根据 `Result` 分支处理失败。

### 字节序和留空位

先按协议字节序把字节转换为整数，再按位域布局读取。下例的 `index` 占 bit 0–7，bit 8–14 留空，`enabled` 占 bit 15。切换 `enabled` 时保留中间 7 位。

```rust
use checked_bitfield::bitfield;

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

小端字段使用 `from_le_bytes` 和 `to_le_bytes`。若逻辑值分布在不连续的位置，按实际布局声明各段，再用普通方法组合。`non_contiguous` 示例把 bit 0–2 和 bit 4–7 组合成 7 位数值，保留 bit 3 的独立开关。它先写可能越界的高位，成功后再写已掩码的低位，避免越界时只更新一半。

## 枚举和嵌套位域

自定义类型必须声明 `#[bits(N)]`，并提供可见的固有关联函数 `const fn from_bits(raw: T) -> Self` 和方法 `const fn into_bits(self) -> T`。`T` 取能容纳 N 位的最小定长无符号整数。例如 3 位用 `u8`，12 位用 `u16`。嵌套位域已生成这两个方法，底层类型也须匹配。

下面用一个示例状态码展示如何保留未知值。嵌套字段的读取方法返回一个独立的值，修改后需写回外层。

```rust
use checked_bitfield::bitfield;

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

`from_bits` 必须能处理字段的所有原始值。枚举中未定义的编码可保留为 `Unknown(raw)`，或按具体协议归一化。宏只检查 `into_bits()` 返回的整数能否放入字段。

## 编译诊断和赋值越界

| 场景 | 结果与处理方式 |
|---|---|
| 总宽度正好等于底层类型位宽 | 正常编译 |
| 总宽度小于底层类型位宽 | 默认警告，未分配的高位仍保留。确认是预留空间后，按提示补 `#[skip(N)]` 字段 |
| 总宽度超过容量 | 编译错误，检查报错处的字段及之前的位宽 |
| 位宽为零、超过字段类型容量、重复声明或给 `skip` 使用非 `()` 类型 | 编译错误，修改字段声明 |
| 普通调用给 4 位字段写入 `16` | `16` 可以用 `u8` 表示，调用返回 `Err`。用 `?` 传播或显式处理错误 |

诊断使用英文。例如 `bitfield 'Header' uses 7 of 8 bits` 表示还剩 1 位。稳定版 Rust 借助 `deprecated` lint 发出这项警告，启用 `deny(deprecated)` 或 `deny(warnings)` 会将其升级为编译错误。

所有生成的方法都支持常量求值。构造固定报文时可在 `const` 中断言写入成功。把下例的 `15` 改为 `16` 就会在编译时失败。仅在常量中保存 `Err` 本身是合法的。

```rust
use checked_bitfield::bitfield;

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

## 本地验证

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps --open
```

README 同时是 crate 首页。`cargo test` 运行这里的 Rust 示例、宏文档中的编译诊断用例、`tests/layout.rs` 的位宽边界测试以及 `tests/public_api.rs` 的 `no_std` 调用方测试。命令行示例由 `cargo run` 单独运行。
