# bitfieldx

[English](README.md) · 简体中文 · [使用参考](docs/reference.zh-CN.md) · [Apache-2.0](LICENSE)

用 Rust 结构体声明位域。`#[bitfield]` 在编译时检查布局，将字段打包进一个无符号整数，并生成可在 `no_std` 中使用的 `const fn` 读写方法。

## 安装

最低版本为 **Rust 1.88.0**。在 `Cargo.toml` 中添加 Git 依赖。

```toml
[dependencies]
bitfieldx = { git = "https://github.com/xiaowine/bitfieldx.git" }
```

如果两个项目目录同级，可改用 `bitfieldx = { path = "../bitfieldx" }`。

## 读写字段

字段从最低位开始排列。下面的 `mode` 占低 3 位，`enabled` 占最高位。`#[skip(4)]` 保留中间 4 位。

```rust
use bitfieldx::bitfield;

#[bitfield(u8)]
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
    control.set_mode(6)?;
    control.set_enabled(true);
    assert!(control.set_mode(8).is_err());
    assert_eq!(control.into_bits(), 0xd6);
    Ok(())
}
```

`mode` 只能写入 `0..=7`。写入 `8` 会返回 `Err`，并保留上一次写入的值。

## 运行示例

在仓库根目录运行 `cargo run --example basic`，将 `basic` 换成其他示例的文件名即可，省略 `.rs`。

- [基础读写](examples/basic.rs) · [越界处理](examples/overflow.rs) · [常量求值](examples/const_eval.rs)
- [保留位](examples/reserved_bits.rs) · [非连续字段](examples/non_contiguous.rs)
- [用 `BitfieldEnum` 自动转换枚举](examples/enum_field.rs) · [手写枚举转换](examples/enum_manual.rs)
- [嵌套位域](examples/nested.rs)
