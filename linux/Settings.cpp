#include "Settings.h"
#include <cstdlib>
#include <fstream>
#include <string>
#include <unistd.h>
#include <vector>

namespace app {
namespace {
namespace fs = std::filesystem;
constexpr std::string_view general = "[General]";

fs::path configHome() {
    const auto *xdg = std::getenv("XDG_CONFIG_HOME");
    if (xdg != nullptr && fs::path(xdg).is_absolute()) {
        return xdg;
    }
    const auto *home = std::getenv("HOME");
    if (home != nullptr && fs::path(home).is_absolute()) {
        return fs::path(home) / ".config";
    }
    return {};
}

std::string_view trimmed(std::string_view text) {
    constexpr std::string_view spaces = " \t\r";
    const auto start = text.find_first_not_of(spaces);
    if (start == std::string_view::npos) {
        return {};
    }
    return text.substr(start, text.find_last_not_of(spaces) - start + 1);
}

// Keep comments, unrelated sections and unknown preferences when editing.
struct Document {
    std::vector<std::string> lines;
    std::optional<std::size_t> section;
    std::optional<std::size_t> match;

    void load(std::istream &input, std::string_view key) {
        bool inGeneral = false;
        for (std::string line; std::getline(input, line);) {
            const auto text = trimmed(line);
            if (text.starts_with('[')) {
                inGeneral = text == general;
                if (inGeneral) {
                    section = lines.size();
                }
            } else if (inGeneral) {
                const auto equals = text.find('=');
                if (equals != std::string_view::npos &&
                    trimmed(text.substr(0, equals)) == key) {
                    match = lines.size();
                }
            }
            lines.push_back(std::move(line));
        }
    }

    std::string replace(const std::string &line) {
        if (match) {
            lines[*match] = line;
        } else if (section) {
            lines.insert(lines.begin() + static_cast<std::ptrdiff_t>(*section) +
                             1,
                         line);
        } else {
            lines.emplace_back(general);
            lines.push_back(line);
        }
        std::string text;
        for (const auto &item : lines) {
            text += item;
            text += '\n';
        }
        return text;
    }
};

bool replaceFile(const fs::path &path, const std::string &text) {
    auto temporary = path.string() + ".XXXXXX";
    const int fd = ::mkstemp(temporary.data());
    if (fd < 0) {
        return false;
    }
    const auto count = ::write(fd, text.data(), text.size());
    const bool closed = ::close(fd) == 0;
    std::error_code error;
    if (closed && count >= 0 &&
        static_cast<std::size_t>(count) == text.size()) {
        fs::rename(temporary, path, error);
        if (!error) {
            return true;
        }
    }
    fs::remove(temporary, error);
    return false;
}

} // namespace

SettingsStore::SettingsStore(bool development) {
    const auto home = configHome();
    if (!home.empty()) {
        const auto *id = development ? "io.github.napolitain.template.dev"
                                     : "io.github.napolitain.template";
        file = home / id / "settings.conf";
    }
}

std::optional<bool> SettingsStore::readBool(std::string_view key) const {
    if (file.empty()) {
        return std::nullopt;
    }
    std::error_code error;
    if (fs::symlink_status(file, error).type() == fs::file_type::not_found) {
        return std::nullopt;
    }
    // A symlink may point at a managed file. Never open pipes or devices.
    if (!fs::is_regular_file(file, error)) {
        return false;
    }
    std::ifstream input(file);
    Document doc;
    doc.load(input, key);
    if (!input.eof() || input.bad()) {
        return false;
    }
    if (!doc.match) {
        return std::nullopt;
    }
    const std::string_view line = doc.lines[*doc.match];
    const auto value = trimmed(line.substr(line.find('=') + 1));
    return value == "true" || value == "1";
}

bool SettingsStore::writeBool(std::string_view key, bool enabled) const {
    if (file.empty()) {
        return false;
    }
    std::error_code error;
    fs::create_directories(file.parent_path(), error);
    if (error) {
        return false;
    }
    Document doc;
    const auto status = fs::symlink_status(file, error);
    if (status.type() != fs::file_type::not_found) {
        // A declaratively managed symlink or read-only file must stay intact.
        constexpr auto writable = fs::perms::owner_write |
                                  fs::perms::group_write |
                                  fs::perms::others_write;
        if (!fs::is_regular_file(status) ||
            (status.permissions() & writable) == fs::perms::none ||
            ::access(file.c_str(), W_OK) != 0) {
            return false;
        }
        std::ifstream input(file);
        doc.load(input, key);
        if (!input.eof() || input.bad()) {
            return false;
        }
    }
    return replaceFile(
        file, doc.replace(std::string(key) + (enabled ? "=true" : "=false")));
}
} // namespace app
