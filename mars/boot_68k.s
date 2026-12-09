        .equ MD_PORT,    0x00a10003
        .equ MD_PORTCTL, 0x00a10009
        .equ MD_VERSION, 0x00a10001
        .equ MD_VDP,     0x00c00004
        .equ MD_DATA,    0x00c00000
        .equ MARS_CTL,   0x00a15100
        .equ MARS_DREQ,  0x00a15107
        .equ MARS_PAD,   0x00a15128
        .equ MARS_FRAME, 0x00a1512a
        .equ MARS_AUDIO, 0x00a1512c
        .equ MARS_READY, 0x00a1512e
        .equ WORK_RAM,   0x00ff0000

        .text
        .long 0x01000000,0x3f0
        .fill 62,4,0x800

        .org 0x100
        .ascii "SEGA 32X        "
        .space 16,0x20
        .ascii "JUMPYBALL"
        .space 39,0x20
        .ascii "JUMPYBALL"
        .space 39,0x20
        .ascii "GM JUMPYBAL-00"
        .word 0
        .ascii "J"
        .space 15,0x20
        .long 0,0,0x00ff0000,0x00ffffff

        .org 0x1f0,0x20
        .ascii "E"
        .space 15,0x20

        .org 0x200
        .rept 64
        .word 0x4ef9
        .long 0x00880800
        .endr

        .org 0x3f0
        bra.s   .Lipl

        .org 0x400
.Lipl:
        .org 0x800
        move.w  #0x2700,sr
        movea.l #0x01000000,sp
        move.b  MD_VERSION,d0
        andi.b  #0x0f,d0
        beq.s   .Lcopy_start
        move.l  #0x53454741,0x00a14000
.Lcopy_start:
        lea     .Lworker(pc),a0
        movea.l #WORK_RAM,a1
        move.w  #((.Lworker_end-.Lworker)/2)-1,d0
.Lcopy:
        move.w  (a0)+,(a1)+
        dbra    d0,.Lcopy
        jmp     WORK_RAM

.Lworker:
        move.w  #0x8004,MD_VDP
        move.w  #0x8104,MD_VDP
        move.w  #0x8c81,MD_VDP
        move.w  #0x8700,MD_VDP
        move.l  #0xc0000000,MD_VDP
        move.w  #0,MD_DATA
        move.w  #0x8144,d1
        move.b  MD_VERSION,d0
        btst    #6,d0
        beq.s   .Ldisplay
        ori.w   #8,d1
.Ldisplay:
        move.w  d1,MD_VDP
        move.b  #0x40,MD_PORTCTL
        move.b  #0x40,MD_PORT

        btst    #0,MARS_CTL+1
        bne.s   .Lenabled
        move.w  #1,MARS_CTL
.Lenabled:
        moveq   #0,d0
        move.l  d0,MARS_PAD
        move.l  d0,MARS_AUDIO
        move.b  d0,MARS_DREQ
        move.w  #0x8003,MARS_CTL
        move.w  #0x4a42,MARS_READY

.Lactive:
        move.w  MD_VDP,d0
        btst    #3,d0
        bne.s   .Lactive
.Lblank:
        move.w  MD_VDP,d0
        btst    #3,d0
        beq.s   .Lblank

        moveq   #0,d0
        move.b  MD_PORT,d0
        andi.w  #0x3f,d0
        move.b  #0,MD_PORT
        nop
        nop
        moveq   #0,d1
        move.b  MD_PORT,d1
        move.b  #0x40,MD_PORT
        andi.w  #0x30,d1
        lsl.w   #2,d1
        or.w    d1,d0
        eori.w  #0xff,d0
        move.w  d0,MARS_PAD
        addq.w  #1,MARS_FRAME
        bra.s   .Lactive
.Lworker_end:
