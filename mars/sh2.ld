ENTRY(mars_master)

MEMORY
{
    cart (rx) : ORIGIN = 0x02001000, LENGTH = 0x003ff000
    ram (rwx) : ORIGIN = 0x06000000, LENGTH = 0x00040000
}

SECTIONS
{
    .ram : {
        KEEP(*(.start32x))
        *(.ramtext .ramtext.*)
        *(.data .data.* .sdata .sdata.*)
        . = ALIGN(4);
    } > ram AT> cart

    mars_load_size = SIZEOF(.ram);

    .bss (NOLOAD) : {
        . = ALIGN(4);
        mars_bss = .;
        *(.bss .bss.* .sbss .sbss.* COMMON)
        . = ALIGN(8);
        mars_end_bss = .;
    } > ram

    .text : {
        *(.text .text.*)
        *(.rodata .rodata.*)
        . = ALIGN(4);
    } > cart

    /DISCARD/ : { *(.comment .note* .eh_frame*) }
}

PROVIDE(_end = mars_end_bss);
PROVIDE(__end = mars_end_bss);
PROVIDE(end = mars_end_bss);
mars_heap_limit = ORIGIN(ram) + LENGTH(ram) - 0x4000;
ASSERT(mars_end_bss <= 0x06038000, "32X program leaves less than 32 KiB of RAM for stack and heap")
