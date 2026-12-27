#pragma once

#include <filesystem>
#include <optional>
#include <string_view>

namespace app {
// Per-user XDG storage, independent of Qt and the desktop environment.
class SettingsStore {
public:
    explicit SettingsStore(bool development);
    [[nodiscard]] std::optional<bool> readBool(std::string_view key) const;
    [[nodiscard]] bool writeBool(std::string_view key, bool enabled) const;

private:
    std::filesystem::path file;
};
} // namespace app
