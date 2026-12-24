#include <windows.h>
#include <stdint.h>
#define API extern "C" __declspec(dllexport)
struct Vtx { float x, y; uint32_t c; int64_t t; };
API uint32_t re_abi_version() { return 1; }
API int64_t re_add(int64_t a, int32_t b) { return a + b; }
API float re_mulf(float a, float b) { return a * b; }
API double re_many(int32_t a, float b, int64_t c, double d, uint32_t e, float f) { return a + b + c + d + e + f; }
API float re_sum(const Vtx* v, size_t n) { float s = 0; for (size_t i = 0; i < n; i++) s += v[i].x * v[i].y + v[i].c + v[i].t; return s; }
API int32_t re_fill(Vtx* out) { out->x = 1.5f; out->y = 2.5f; out->c = 7; out->t = -9000000000LL; return 0; }
API uint32_t re_tid() { return GetCurrentThreadId(); }
