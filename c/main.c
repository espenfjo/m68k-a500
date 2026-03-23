#include "stdio.h"
int pi_digits(char *out, int digits);

void main()
{
    // puts("Hello world\n\0");
    int digits = 300;
    char out[digits + 3];

    if (pi_digits(out, digits) == 0)
    {

        puts(out);
    }
    else
    {
        puts("We got -1?\n");
    }
    puts("\n");
}