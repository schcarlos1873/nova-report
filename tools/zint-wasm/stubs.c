/* Saídas em arquivo (EPS, SVG, EMF) não existem no sandbox: o Nova Report usa só o
 * buffer vetorial. Estes stubs substituem ps.c, svg.c e emf.c para não puxar funções de
 * arquivo da libc (que viram importações WASI, recusadas pela ABI v1). */
#include "zint.h"
#include <string.h>

static int no_files(struct zint_symbol *symbol) {
    strcpy(symbol->errtxt, "Saída em arquivo indisponível nesta compilação (só buffer vetorial)");
    return ZINT_ERROR_FILE_ACCESS;
}
int zint_ps_plot(struct zint_symbol *symbol) { return no_files(symbol); }
int zint_svg_plot(struct zint_symbol *symbol) { return no_files(symbol); }
int zint_emf_plot(struct zint_symbol *symbol, int rotate_angle) { (void)rotate_angle; return no_files(symbol); }

/* WASI inerte. A libc alcança estas funções via sprintf/abort (stdio e saída do
 * processo), mas nenhuma é usada de fato pelo caminho de codificação. Definindo-as aqui,
 * o linker não gera importações `wasi_snapshot_preview1.*`: o módulo só importa
 * `typst_env`, como exige o sandbox (RNF-BC-SEG-01). */
#include <stdint.h>
#define WASI_EBADF 8
int32_t __imported_wasi_snapshot_preview1_clock_time_get(int32_t id, int64_t precision, int32_t out) {
    (void)id; (void)precision; *(uint64_t *)(uintptr_t)out = 0; return 0; /* tempo fixo: determinismo */
}
int32_t __imported_wasi_snapshot_preview1_fd_close(int32_t fd) { (void)fd; return WASI_EBADF; }
int32_t __imported_wasi_snapshot_preview1_fd_fdstat_get(int32_t fd, int32_t out) { (void)fd; (void)out; return WASI_EBADF; }
int32_t __imported_wasi_snapshot_preview1_fd_prestat_get(int32_t fd, int32_t out) { (void)fd; (void)out; return WASI_EBADF; }
int32_t __imported_wasi_snapshot_preview1_fd_prestat_dir_name(int32_t fd, int32_t p, int32_t n) { (void)fd; (void)p; (void)n; return WASI_EBADF; }
int32_t __imported_wasi_snapshot_preview1_fd_read(int32_t fd, int32_t iov, int32_t n, int32_t out) { (void)fd; (void)iov; (void)n; (void)out; return WASI_EBADF; }
int32_t __imported_wasi_snapshot_preview1_fd_seek(int32_t fd, int64_t off, int32_t wh, int32_t out) { (void)fd; (void)off; (void)wh; (void)out; return WASI_EBADF; }
int32_t __imported_wasi_snapshot_preview1_fd_write(int32_t fd, int32_t iov, int32_t n, int32_t out) { (void)fd; (void)iov; (void)n; (void)out; return WASI_EBADF; }
_Noreturn void __imported_wasi_snapshot_preview1_proc_exit(int32_t code) { (void)code; __builtin_trap(); }
