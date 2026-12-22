// Capital S: the C preprocessor reads this file first.
#define RESULT 42
.globl _answer
.p2align 2
_answer:
#if defined(__arm64__)
    mov w0, #RESULT
#else
    movl $RESULT, %eax
#endif
    ret
