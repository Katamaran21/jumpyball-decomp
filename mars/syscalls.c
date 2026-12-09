#include <errno.h>
#include <stddef.h>
#include <sys/stat.h>
#include <sys/types.h>

#undef errno
extern int errno;
extern char mars_end_bss[] __asm__("mars_end_bss");
extern char mars_heap_limit[] __asm__("mars_heap_limit");

static int Fail(int error)
{
    errno = error;
    return -1;
}

void *_sbrk(ptrdiff_t amount)
{
    static char *heap = mars_end_bss;
    char *previous = heap;

    if (amount < mars_end_bss - heap || amount > mars_heap_limit - heap) {
        Fail(ENOMEM);
        return (void *)-1;
    }
    heap += amount;
    return previous;
}

int _open(const char *path, int flags, int mode)
{
    (void)path;
    (void)flags;
    (void)mode;
    return Fail(ENOENT);
}

int _close(int fd) { (void)fd; return Fail(EBADF); }
int _isatty(int fd) { (void)fd; return Fail(EBADF); }

ssize_t _read(int fd, void *buffer, size_t length)
{
    (void)fd;
    (void)buffer;
    (void)length;
    return Fail(EBADF);
}

ssize_t _write(int fd, const void *buffer, size_t length)
{
    (void)fd;
    (void)buffer;
    (void)length;
    return Fail(EBADF);
}

off_t _lseek(int fd, off_t offset, int whence)
{
    (void)fd;
    (void)offset;
    (void)whence;
    return Fail(EBADF);
}

int _fstat(int fd, struct stat *info)
{
    (void)fd;
    (void)info;
    return Fail(EBADF);
}

int _getpid(void) { return 1; }
int _kill(int pid, int signal) { (void)pid; (void)signal; return Fail(ENOSYS); }
void _exit(int status) { (void)status; for (;;) {} }
