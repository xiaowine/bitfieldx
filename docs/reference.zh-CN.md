# 位域使用参考

[快速开始](../README.zh-CN.md) · [English](reference.md)

## 存储与布局

将 `#[bitfield(T)]` 用于具名字段结构体，`T` 可选 `u8`、`u16`、`u32`、`u64` 或 `u128`。宏为 `T` 生成 `#[repr(transparent)]` 包装类型，生成的代码只使用 `core` 的安全接口。将 `#[derive(...)]` 放在 `#[bitfield(T)]` 之后，派生宏就会作用于包装类型。结构体不支持泛型和 `where` 子句。

字段从最低位（第 0 位）起按声明顺序连续排列。调整顺序或宽度会改变编码。

| 声明 | 位数 | 写入行为 |
|---|---:|---|
| `enabled: bool` | 1 | 直接写入 |
| `index: u8` | 8 | 直接写入 |
| `#[bits(4)] priority: u8` | 4 | 接受 `0..=15` |
| `#[skip(3)] reserved: ()` | 3 | 不生成读写方法 |
| `#[bits(2)] state: State` | 2 | 检查编码结果 |

`#[bits(N)]` 只改变存储位宽，读写接口仍使用原 Rust 类型。无符号整数默认占完整位宽。基础类型可以直接写类型名，也可以使用 `core::primitive` 或 `std::primitive` 路径，开头的 `::` 可省略。底层存储类型与枚举的未知值类型也遵循这一规则。宏不解析类型别名，也不支持有符号整数、`usize`、`isize`、浮点数、数组或引用作为原生字段。

`#[skip(N)]` 将保留位计入总宽度。写入其他字段时，保留位维持原值。需要将保留位初始化为零时，可使用 `from_bits(0)` 或派生 `Default`。

## 布局诊断

`N` 必须是正整数字面量。每个字段至多使用一个布局属性。位宽为零、字段超出自身类型的位宽或将 `#[skip]` 用于非 `()` 类型都会导致编译失败。

- 总宽度超出容量时，编译错误指向第一个放不下的字段。
- 高位未分配时，宏保留这些位并默认发出警告。若有意留空，可用 `#[skip(N)]` 显式预留。警告通过 `deprecated` lint 发出。在 `#[bitfield(T)]` 下方添加 `#[allow(deprecated)]` 或 `#[deny(deprecated)]` 可单独调整该声明的警告级别。

## 生成的方法

所有方法均为 `const fn`。整数转换方法沿用结构体的可见性，字段读写方法沿用字段的可见性。字段文档注释会传给读取方法。

| 方法 | 行为 |
|---|---|
| `from_bits(bits: T) -> Self` | 保留所有位，不校验协议语义。 |
| `into_bits(self) -> T` | 消耗包装值并返回完整整数。若需继续使用，可派生 `Clone, Copy`。 |
| `field(&self) -> F` | 按值返回字段。 |
| `set_field(&mut self, value: F)` | 直接写入布尔值或全宽无符号整数。 |
| `set_field(&mut self, value: F) -> Result<(), &'static str>` | 写入窄整数或自定义类型前检查编码范围。返回 `Err` 时所有位保持原样。 |

缩小整数字段的宽度会改变写入方法的返回类型。用 `?` 或匹配 `Result` 处理写入失败。错误文本仅用于展示。

字段名必须唯一，包括留空字段。生成的方法名不能互相冲突，也不能与 `from_bits` 或 `into_bits` 重名。用 `r#type` 声明关键字字段会生成 `r#type()` 和 `set_type(value)`。

## 字节序

读取字段前，先按协议字节序把字节转换为整数。下例使用大端字节序。小端数据使用 `from_le_bytes` 和 `to_le_bytes`。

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

## 非连续字段

按实际位置声明各段，再用普通方法组合。[非连续字段示例](../examples/non_contiguous.rs) 将第 0–2 位和第 4–7 位合为一个 7 位数值，保留第 3 位的开关。先写可能越界的高位，再写已掩码的低位，可以避免越界时只更新一半。

## 自定义类型

使用 `#[bits(N)]` 并提供两个可见的固有方法 `const fn from_bits(raw: T) -> Self` 和 `const fn into_bits(self) -> T`。`T` 取能容纳 `N` 位的最小定长无符号整数，例如 3 位用 `u8`，12 位用 `u16`。

### 枚举

`#[derive(BitfieldEnum)]` 会生成双向转换方法。无字段变体沿用 Rust 的枚举编号，默认从 0 开始。显式指定编码时，使用无符号整数字面量，并声明整数 `#[repr]`。枚举需要一个单字段元组变体来保存未知编码，名称不限。该变体的字段类型（`u8` 至 `u128` 的定长无符号整数）决定转换类型。它也参与 Rust 编号，连续编码时建议放在最后。

即使已知变体覆盖了窄字段的所有编码，`from_bits` 仍接受底层整数的全部取值。解码时优先匹配已知变体。例如下文的 `State::Unknown(1)` 写入后再读取会得到 `State::Ready`，原始编码仍为 `1`。

需要自定义映射规则时，可以省略派生宏，手写两个 `const fn` 转换方法。[手写示例](../examples/enum_manual.rs) 将 `1` 和 `2` 都读作 `Active`，写入 `Active` 时统一使用 `1`，同时保留未知编码。

```rust
use bitfieldx::{BitfieldEnum, bitfield};

#[derive(BitfieldEnum, Debug, PartialEq)]
#[repr(u8)]
enum State {
    Ready = 1,
    Unknown(u8),
}

#[bitfield(u8)]
struct Status {
    #[bits(2)]
    state: State,
    #[skip(6)]
    reserved: (),
}

let mut status = Status::from_bits(0x83);
assert_eq!(status.state(), State::Unknown(3));
assert!(status.set_state(State::Unknown(4)).is_err());
status.set_state(State::Ready).unwrap();
assert_eq!(status.into_bits(), 0x81);
```

### 嵌套位域

底层整数类型匹配的位域已经提供了这两个转换方法。读取嵌套位域得到的是独立的值，修改后需要写回外层。

```rust
use bitfieldx::bitfield;

#[bitfield(u8)]
struct Version {
    #[bits(4)]
    minor: u8,
    #[bits(4)]
    major: u8,
}

#[bitfield(u16)]
struct Header {
    sequence: u8,
    #[bits(8)]
    version: Version,
}

let mut header = Header::from_bits(0x1207);
let mut version = header.version();
version.set_minor(3).unwrap();
assert_eq!(header.version().minor(), 2);
header.set_version(version).unwrap();
assert_eq!(header.into_bits(), 0x1307);
```

## 常量求值

常量可以保存 `Err`。要让越界写入在编译时失败，可以在常量中断言写入成功。把下例的 `15` 改成 `16` 就会在常量求值时触发断言失败。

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
