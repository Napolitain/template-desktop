#include "Permissions.h"

#include <bit>
#include <cerrno>
#include <dirent.h>
#include <functional>
#include <linux/landlock.h>
#include <netinet/in.h>
#include <sys/syscall.h>
#include <sys/uio.h>
#include <unistd.h>

namespace {
bool can_bind(bool expected) {
    const int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) {
        return false;
    }
    sockaddr_in local{};
    local.sin_family = AF_INET;
    local.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    const auto address = std::bit_cast<sockaddr>(local);
    const int result = bind(fd, &address, sizeof(address));
    const bool ok = expected ? result == 0 : (result < 0 && errno == EACCES);
    close(fd);
    return ok;
}
} // namespace

// CTest runs this in a fresh process. Compare access before and after setup.
int main() {
    const long abi = std::invoke(::syscall, SYS_landlock_create_ruleset,
                                 nullptr, 0UL, LANDLOCK_CREATE_RULESET_VERSION);
    auto *original = opendir(".");
    if (original == nullptr || !can_bind(true)) {
        return 1;
    }
    closedir(original);
    const long before = process_vm_readv(getpid(), nullptr, 0, nullptr, 0, 0);
    security::restrict_process();
    auto *directory = opendir(".");
    if (directory == nullptr || !can_bind(abi < 4)) {
        return 2;
    }
    closedir(directory);
    const long after = process_vm_readv(getpid(), nullptr, 0, nullptr, 0, 0);
#ifdef APP_SECCOMP
    if (before == 0 && (after != -1 || errno != EPERM)) {
        return 5;
    }
#else
    if (before != after) {
        return 5;
    }
#endif
    return 0;
}
