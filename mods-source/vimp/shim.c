/* __movsb for the linker: the MSVC headers declare it, clang's intrinsics do not give it a body here. */
#include <stddef.h>
void __movsb(unsigned char *d, unsigned char const *s, size_t n) { __asm__ __volatile__("rep movsb" : "+D"(d), "+S"(s), "+c"(n) : : "memory"); }
