use syn::{Ident, TypePath};

// A user path such as wire::u8 is not evidence of an eight-bit integer.
pub(super) fn primitive_ident(ty: &TypePath) -> Option<&Ident> {
    let path = &ty.path;
    if ty.qself.is_some() {
        return None;
    }
    if let Some(id) = path.get_ident() {
        return Some(id);
    }
    let segments = &path.segments;
    if segments.len() == 3
        && (segments[0].ident == "core" || segments[0].ident == "std")
        && segments[1].ident == "primitive"
        && segments.iter().all(|s| s.arguments.is_none())
    {
        return Some(&segments[2].ident);
    }
    None
}

pub(super) fn unsigned(ty: &TypePath) -> Option<(&Ident, u32)> {
    let id = primitive_ident(ty)?;
    Some((id, unsigned_width(id)?))
}

pub(super) fn unsigned_width(ty: &Ident) -> Option<u32> {
    if ty == "u8" {
        Some(8)
    } else if ty == "u16" {
        Some(16)
    } else if ty == "u32" {
        Some(32)
    } else if ty == "u64" {
        Some(64)
    } else if ty == "u128" {
        Some(128)
    } else {
        None
    }
}
