#include "stdio.h"
int pi_digits(char *out, int digits);

void main()
{
    puts("Hello world\n\0");

    char digits;
    pi_digits(&digits, 10000);
}