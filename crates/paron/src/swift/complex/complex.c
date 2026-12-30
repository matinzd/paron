/* What clang calls to divide complex numbers: __divsc3 and __divdc3 of compiler-rt.
 *
 * Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
 * See https://llvm.org/LICENSE.txt for license information.
 * SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
 *
 * On a Mac the functions are in a library of Apple's compiler, and the system does not have them
 * for arm64, so paron compiles this file for each app that it links on Linux.
 *
 * Changed by paron: divsc3.c and divdc3.c are one macro, which needs no other file of compiler-rt
 * and calls the functions of the system instead. */

/* From math.h. */
float logbf(float), scalbnf(float, int), fabsf(float), copysignf(float, float);
double logb(double), scalbn(double, int), fmax(double, double), fabs(double);
double copysign(double, double);
#define INFINITY __builtin_inff()
#define isfinite(x) __builtin_isfinite(x)
#define isinf(x) __builtin_isinf(x)
#define isnan(x) __builtin_isnan(x)

/* Not the same as fmaxf for a signalling NaN. */
static float larger(float x, float y) { return isnan(x) || x < y ? y : x; }

/* (a + b * i) / (c + d * i) */
#define DIVIDE(name, real, logb, scalbn, larger, fabs, copysign)                                   \
    __attribute__((visibility("hidden"))) real _Complex name(real a, real b, real c, real d) {     \
        int scale = 0;                                                                             \
        real power = logb(larger(fabs(c), fabs(d)));                                               \
        if (isfinite(power)) {                                                                     \
            scale = (int)power;                                                                    \
            /* The one of the system changes the bits of a signalling NaN. */                       \
            c = isnan(c) ? c : scalbn(c, -scale);                                                  \
            d = isnan(d) ? d : scalbn(d, -scale);                                                  \
        }                                                                                          \
        real divisor = c * c + d * d;                                                              \
        real x = scalbn((a * c + b * d) / divisor, -scale);                                        \
        real y = scalbn((b * c - a * d) / divisor, -scale);                                        \
        if (isnan(x) && isnan(y)) {                                                                \
            if (divisor == 0 && (!isnan(a) || !isnan(b))) {                                        \
                x = copysign(INFINITY, c) * a;                                                     \
                y = copysign(INFINITY, c) * b;                                                     \
            } else if ((isinf(a) || isinf(b)) && isfinite(c) && isfinite(d)) {                     \
                a = copysign(isinf(a) ? 1 : 0, a);                                                 \
                b = copysign(isinf(b) ? 1 : 0, b);                                                 \
                x = INFINITY * (a * c + b * d);                                                    \
                y = INFINITY * (b * c - a * d);                                                    \
            } else if (isinf(power) && power > 0 && isfinite(a) && isfinite(b)) {                  \
                c = copysign(isinf(c) ? 1 : 0, c);                                                 \
                d = copysign(isinf(d) ? 1 : 0, d);                                                 \
                x = 0 * (a * c + b * d);                                                           \
                y = 0 * (b * c - a * d);                                                           \
            }                                                                                      \
        }                                                                                          \
        real _Complex result;                                                                      \
        __real__ result = x;                                                                       \
        __imag__ result = y;                                                                       \
        return result;                                                                             \
    }

DIVIDE(__divsc3, float, logbf, scalbnf, larger, fabsf, copysignf)
DIVIDE(__divdc3, double, logb, scalbn, fmax, fabs, copysign)
