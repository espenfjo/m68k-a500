/* Calculate pi to X decimal digits, no stdlib required.
   Writes "3.1415..." into `out`, null-terminated.
   Caller must provide a large enough output buffer.

   For `digits` decimal places, `out` should be at least digits + 3 bytes:
   "3" + "." + digits + '\0'
*/

#include "stdio.h"
typedef unsigned int u32;
typedef unsigned long usize;

int pi_digits(char *out, int digits)
{
    /* Enough workspace for the spigot algorithm.
       Rough rule: len ~= digits * 10 / 3 + a bit extra.
       Adjust PI_MAX_DIGITS if needed.
    */
    enum
    {
        PI_MAX_DIGITS = 10000
    };
    enum
    {
        ARR_LEN = PI_MAX_DIGITS * 10 / 3 + 2
    };

    static u32 a[ARR_LEN];

    usize i, j;
    u32 q, x;
    u32 nines = 0;
    u32 predigit = 0;

    if (digits > PI_MAX_DIGITS)
    {
        return -1; /* too many digits for static workspace */
    }

    /* Initialize workspace */
    for (i = 0; i < (digits * 10 / 3 + 2); ++i)
    {
        a[i] = 2;
    }

    /* Produce decimal digits */
    {
        usize out_pos = 0;
        usize len = digits * 10 / 3 + 2;
        int have_predigit = 0;

        for (j = 0; j < digits + 1; ++j)
        {
            q = 0;

            for (i = len; i > 0; --i)
            {
                x = 10 * a[i - 1] + q * (u32)i;
                a[i - 1] = x % (2 * (u32)i - 1);
                q = x / (2 * (u32)i - 1);
            }

            a[0] = q % 10;
            q = q / 10;

            if (!have_predigit)
            {
                predigit = q;
                have_predigit = 1;
                continue;
            }

            if (q == 9)
            {
                ++nines;
            }
            else if (q == 10)
            {
                /* Emit predigit + 1 */
                if (out_pos == 0)
                {
                    out[out_pos++] = (char)('0' + (predigit + 1));
                    out[out_pos++] = '.';
                }
                else
                {
                    out[out_pos++] = (char)('0' + (predigit + 1));
                }

                while (nines != 0)
                {
                    out[out_pos++] = '0';
                    --nines;
                }

                predigit = 0;
            }
            else
            {
                /* Emit predigit */
                if (out_pos == 0)
                {
                    out[out_pos++] = (char)('0' + predigit);
                    out[out_pos++] = '.';
                }
                else
                {
                    out[out_pos++] = (char)('0' + predigit);
                }

                predigit = q;

                while (nines != 0)
                {
                    out[out_pos++] = '9';
                    --nines;
                }
            }
        }

        if (out_pos == 0)
        {
            out[out_pos++] = (char)('0' + predigit);
            out[out_pos++] = '.';
        }
        else
        {
            out[out_pos++] = (char)('0' + predigit);
        }

        while (nines != 0)
        {
            out[out_pos++] = '9';
            --nines;
        }

        out[out_pos] = '\0';
    }

    return 0;
}
