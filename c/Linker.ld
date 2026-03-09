 OUTPUT_FORMAT("binary")
   ENTRY(_start)

   SECTIONS
   {
     . = 0x000000;
     .vectors :
     {
       KEEP(*(.vectors))
     }

     . = 0x000100;
     .text :
     {
       *(.text*)
       *(.rodata*)
       *(.data*)
     }

     .bss :
     {
       *(.bss*)
       *(COMMON)
     }
   }