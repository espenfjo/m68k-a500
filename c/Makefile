S_SOURCES := $(wildcard *.s)
C_SOURCES := $(wildcard *.c)
CPP_SOURCES := $(wildcard *.cpp)

OBJ := $(C_SOURCES:.c=.o) $(CPP_SOURCES:.cpp=.o) $(S_SOURCES:.s=.o)

os.bin: $(OBJ) Linker.ld
	m68k-elf-gcc -T Linker.ld -o $@ -O3 -m68000 -Wall -Wextra -nostdlib -fno-PIE -ffreestanding $(OBJ) -lgcc

%.o: %.s
	m68k-elf-as -m68000 -o $@ $<

%.o: %.c
	m68k-elf-gcc -static-libgcc -m68000 -c $< -o $@ -ffreestanding -nostdlib -O3 -Wall -Wextra -fno-PIC

%.o: %.cpp
	m68k-elf-g++ -m68000 -c $< -o $@ -ffreestanding -O3 -Wall -Wextra -nostdlib -fno-PIC

clean:
	rm -rf $(OBJ) os.bin