#include "Permissions.h"

#include <cerrno>
#include <cstdint>
#include <cstdlib>
#include <functional>
#include <iostream>
#include <linux/landlock.h>
#include <string_view>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <unistd.h>

#ifdef APP_SECCOMP
#include <array>
#include <seccomp.h>
#endif

namespace {
// Stable prefix of landlock_ruleset_attr, including on older build hosts.
struct Rights {
    std::uint64_t files{};
    std::uint64_t network{};
};

Rights policy(int abi) {
    Rights rights;
    // Keep settings, IPC, outgoing updates and child processes available.
    if (abi >= 4) {
        rights.network = 1; // LANDLOCK_ACCESS_NET_BIND_TCP
    }
    return rights;
}

int install_landlock(int abi) {
    if (abi < 1) {
        return abi;
    }
    const auto rights = policy(abi);
    if (rights.files == 0 && rights.network == 0) {
        return -EOPNOTSUPP;
    }
    const auto size = sizeof(rights);
    const int fd = static_cast<int>(
        std::invoke(::syscall, SYS_landlock_create_ruleset, &rights, size, 0U));
    if (fd < 0) {
        return -errno;
    }
    // Add any narrowly scoped path or port rules here before restriction.
    const bool success =
        std::invoke(::prctl, PR_SET_NO_NEW_PRIVS, 1UL, 0UL, 0UL, 0UL) == 0 &&
        std::invoke(::syscall, SYS_landlock_restrict_self, fd, 0U) == 0;
    const int result = success ? 1 : -errno;
    close(fd);
    return result;
}

int install_seccomp() {
#ifdef APP_SECCOMP
    constexpr std::array blocked{SCMP_SYS(ptrace),
                                 SCMP_SYS(bpf),
                                 SCMP_SYS(perf_event_open),
                                 SCMP_SYS(process_vm_readv),
                                 SCMP_SYS(process_vm_writev),
                                 SCMP_SYS(pidfd_getfd)};
    auto *filter = seccomp_init(SCMP_ACT_ALLOW);
    if (filter == nullptr) {
        return -ENOMEM;
    }
    int result = 0;
    for (const int number : blocked) {
        result = seccomp_rule_add_array(filter, SCMP_ACT_ERRNO(EPERM), number,
                                        0, nullptr);
        if (result != 0) {
            break;
        }
    }
    if (result == 0) {
        result = seccomp_load(filter);
    }
    seccomp_release(filter);
    return result == 0 ? 1 : result;
#else
    return 0;
#endif
}
} // namespace

void security::restrict_process() noexcept {
    const int saved = errno;
    int abi = static_cast<int>(
        std::invoke(::syscall, SYS_landlock_create_ruleset, nullptr, 0UL,
                    LANDLOCK_CREATE_RULESET_VERSION));
    if (abi < 0) {
        abi = -errno;
    }
    const int landlock = install_landlock(abi);
    const int seccomp = install_seccomp();
    const char *diagnostics = std::getenv("TEMPLATE_SECURITY_DIAGNOSTICS");
    if (diagnostics != nullptr && std::string_view(diagnostics) == "1") {
        std::cerr << "security: landlock_abi=" << abi
                  << " landlock=" << landlock << " seccomp=" << seccomp << '\n';
    }
    errno = saved;
}
