#include "m68k.h"

int putchar(int value)
{
    *UART_TX_ADDR = (unsigned char)value;
    return value;
}

int puts(const char *str)
{
    int w = 1;

    for (const char *c = str; *c != 0x00; c++)
    {
        putchar((int)*c);
        w++;
    }
    return w;
}