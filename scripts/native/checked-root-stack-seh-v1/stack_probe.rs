#![no_std]

// Versioned, inactive Win64 stack-only carrier; never co-link the old provider.
#[cfg(not(all(
    target_arch = "x86_64",
    target_os = "windows",
    target_env = "msvc",
)))]
compile_error!("the framed stack carrier requires x86_64-pc-windows-msvc");

// This no-call frame preserves incoming stack alignment rather than assuming
// a particular RSP modulo 16. The 16 bytes below entry are private as in the
// old two-push helper. Windows unwind only describes the stack allocation;
// the ordinary path saves/restores the volatile argument registers itself.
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
    .seh_proc __chkstk
__chkstk:
.Lchkstk_seh_entry:
    sub rsp, 16
    .seh_stackalloc 16
    .seh_endprologue

    mov qword ptr [rsp + 8], rcx
    mov qword ptr [rsp], rdx
    mov rcx, rsp
    mov rdx, rcx
    sub rdx, rax
.Lchkstk_seh_probe:
    sub rcx, 0x1000
    test qword ptr [rcx], 0
    cmp rcx, rdx
    ja .Lchkstk_seh_probe
    mov rdx, qword ptr [rsp]
    mov rcx, qword ptr [rsp + 8]

    add rsp, 16
    ret
    .seh_endproc

    .globl _chkstk
    .def _chkstk
    .scl 2
    .type 0
    .endef
_chkstk:
    jmp .Lchkstk_seh_entry
"#
);
