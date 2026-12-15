//! Windows x64 MSVC only. The independent C translation unit checks these
//! same values with sizeof, _Alignof and offsetof against the shipped header.
#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

use std::mem::{align_of, offset_of, size_of};
use wang_embed::{WangConfig, WangError, WangStatus, WangValue, WANG_EMBED_ABI_VERSION};

#[test]
fn checked_v1_host_layout_and_statuses() {
    assert_eq!(WANG_EMBED_ABI_VERSION, 1);
    assert_eq!(
        [
            WangStatus::Ok,
            WangStatus::Null,
            WangStatus::Invalid,
            WangStatus::Compile,
            WangStatus::Runtime,
            WangStatus::NoFunction,
            WangStatus::UnsupportedValue,
            WangStatus::Blocking,
            WangStatus::Unknown,
            WangStatus::StaleHandle,
            WangStatus::AbiMismatch,
        ]
        .map(WangStatus::as_i32),
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
    );

    macro_rules! layout {
        ($ty:ty, $bytes:literal, $($field:ident => $offset:literal),+) => {
            assert_eq!((size_of::<$ty>(), align_of::<$ty>()), ($bytes, 8));
            $(assert_eq!(offset_of!($ty, $field), $offset);)+
        };
    }
    layout!(
        WangConfig, 56, sandbox_root => 0, sandbox_root_len => 8, allowed_modules => 16,
        allowed_count => 24, single_thread => 32, error_cb => 40, error_user => 48
    );
    layout!(WangValue, 48, kind => 0, i => 8, u => 16, f => 24, s => 32, s_len => 40);
    layout!(
        WangError, 56, code => 0, module => 8, module_len => 16,
        path => 24, path_len => 32, message => 40, message_len => 48
    );
}
