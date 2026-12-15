#![no_std]

// Optional, explicitly built Win64 stack-probe object. Not a Cargo target.
#[cfg(not(all(
    target_arch = "x86_64",
    target_os = "windows",
    target_env = "msvc",
)))]
compile_error!("the checked-root stack carrier requires x86_64-pc-windows-msvc");

// Preserve crates/wang-aot/src/chkstk.asm, including its two distinct
// public entry addresses. These are custom assembly entries, not Rust-call
// ABI functions. Use an intra-section label for the alias jump so it need
// not pass through an external symbol or induce an interposition relocation.
#[cfg(all(
    target_arch = "x86_64",
    target_os = "windows",
    target_env = "msvc",
))]
core::arch::global_asm!(
    r#"
    .text

    .globl __chkstk
    .def __chkstk
    .scl 2
    .type 32
    .endef
__chkstk:
.Lchkstk_entry:
    push rcx
    push rdx
    mov rcx, rsp
    mov rdx, rcx
    sub rdx, rax
.Lchkstk_probe:
    sub rcx, 0x1000
    test qword ptr [rcx], 0
    cmp rcx, rdx
    ja .Lchkstk_probe
    pop rdx
    pop rcx
    ret

    .globl _chkstk
    .def _chkstk
    .scl 2
    .type 0
    .endef
_chkstk:
    jmp .Lchkstk_entry
"#
);
