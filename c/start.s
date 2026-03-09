.global _start
.section .vectors, "a"
.long 0x0001FFFC      /* initial SSP */
.long _start          /* initial PC */

.section .text
_start:
	/* Enable interrupts */
	/* ANDI.W #0xF8FF, %sr */

	/* Disable interrupts */
	ORI.W #0x700, %sr
	
	JSR main
    STOP #0x2700
