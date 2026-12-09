        .section .start32x,"ax"
        .align 2
        .global mars_vectors,mars_master,mars_slave

mars_vectors:
        .long mars_master,0x06040000,mars_master,0x06040000
        .rept 124
        .long mars_halt
        .endr

mars_master:
        mov.l   .Lstack,r15
        mov     #15,r0
        shll2   r0
        shll2   r0
        ldc     r0,sr
        mov.l   .Lvectors,r0
        ldc     r0,vbr
        mov.l   .Lccr,r0
        mov     #0x10,r1
        mov.b   r1,@r0

        mov.l   .Lmastercomm,r1
        mov.l   .Lmasterok,r0
        mov.l   r0,@r1
        mov.l   .Lready,r1
        mov.w   .Lreadyvalue,r2
.Lwait:
        mov.w   @r1,r0
        cmp/eq  r2,r0
        bf      .Lwait

        mov.l   .Lbss,r1
        mov.l   .Lendbss,r2
        mov     #0,r0
.Lclear:
        cmp/hs  r2,r1
        bt      .Lgame
        mov.l   r0,@r1
        bra     .Lclear
        add     #4,r1
.Lgame:
        mov.l   .Lccr,r0
        mov     #0x11,r1
        mov.b   r1,@r0
        mov.l   .Lmain,r0
        mov     #0,r4
        jsr     @r0
        mov     #0,r5

mars_halt:
        bra     mars_halt
        nop

mars_slave:
        mov.l   .Lslavestack,r15
        mov     #15,r0
        shll2   r0
        shll2   r0
        ldc     r0,sr
        mov.l   .Lvectors,r0
        ldc     r0,vbr
        mov.l   .Lccr,r0
        mov     #0x11,r1
        mov.b   r1,@r0
        mov.l   .Lslavecomm,r1
        mov.l   .Lslaveok,r0
        mov.l   r0,@r1
        mov.l   .Laudio,r0
        jsr     @r0
        nop
        bra     mars_halt
        nop

        .align 2
.Lstack:     .long 0x06040000
.Lslavestack:.long 0x0603e000
.Lvectors:   .long mars_vectors
.Lccr:       .long 0xfffffe92
.Lmastercomm:.long 0x20004020
.Lslavecomm: .long 0x20004024
.Lmasterok:  .long 0x4d5f4f4b
.Lslaveok:   .long 0x535f4f4b
.Lready:     .long 0x2000402e
.Lbss:       .long mars_bss
.Lendbss:    .long mars_end_bss
.Lmain:      .long _main
.Laudio:     .long _Mars_AudioRun
.Lreadyvalue:.word 0x4a42
