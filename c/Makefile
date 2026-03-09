S_SOURCES = $(wildcard c*.s)
C_SOURCES = $(wildcard *.c)
HEADERS = $(wildcard *.h)

OBJ = ${C_SOURCES:.c=.o} ${S_SOURCES:.s=.o} 

os.bin: start.o main.o ${OBJ} Linker.ld
	m68k-elf-gcc -T Linker.ld -o os.bin -O2 -m68000 -Wall -Wextra -nostdlib start.o  -fno-PIE ${OBJ} -ffreestanding -lgcc

%.o: %.s
	m68k-elf-as -m68000 -o $@ $<

%.o: %.c %.h
	m68k-elf-gcc -static-libgcc -m68000 -c $< -o $@ -ffreestanding -nostdlib -O0 -Wall -Wextra -nostdlib -fno-PIC

%.o: %.cpp %.h
	m68k-elf-g++ -m68000 -c $< -o $@ -ffreestanding -O2 -Wall -Wextra -nostdlib -fno-PIC

clean:
	rm -rf ${OBJ} main.o start.o