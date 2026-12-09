; Real x64 stack-probe intrinsic for the freestanding AOT runtime.
;
; MSVC emits `call __chkstk` for functions whose stack frame exceeds one
; guard page. Contract (Win64 ABI):
;   - entry: rax = number of bytes the caller will subtract from rsp
;   - body : touch every 4 KiB page in [rsp-rax, rsp] so the guard page is
;            committed by the OS instead of faulting on a later store
;   - exit : rax unchanged; rcx/rdx restored; returns to caller, which then
;            does `sub rsp, rax`.
;
; The freestanding link has no CRT to supply this intrinsic, so the runtime
; object provides it directly. Both the decorated `__chkstk` symbol and the
; plain `_chkstk` alias are exported.

PUBLIC  __chkstk
PUBLIC  _chkstk

.code

__chkstk PROC
        push    rcx
        push    rdx
        mov     rcx, rsp            ; S: current stack after pushes
        mov     rdx, rcx
        sub     rdx, rax            ; rdx = frame bottom (S - rax)
probe:
        sub     rcx, 01000h         ; step one page down
        test    qword ptr [rcx], 0  ; touch the page, commit guard if needed
        cmp     rcx, rdx
        ja      probe               ; keep going until below frame bottom
        pop     rdx
        pop     rcx
        ret
__chkstk ENDP

_chkstk:
        jmp     __chkstk

END
